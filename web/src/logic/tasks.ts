import { useCallback, useEffect, useRef, useState } from 'react';
import { api, toApiError } from '../api/client';
import type { Loss } from '../api/submodules';
import type { Card, NewTask, Project, Task, TaskCheck, TaskChanges, TaskState, TaskSummary, FileDiff } from '../api/types';
import { useI18n } from '../i18n';
import { announce, announceUsage } from '../lib/changed';
import { useKept } from '../lib/kept';
import { sameContent, useResource } from '../lib/useResource';
import { takeHandover, useHandover } from './handover';
import { useSecretCheck } from './secrets';
import { describeLoss } from '../lib/submodules';
import { useAction, useShell } from './shell';

export const isActive = (state: TaskState) => state === 'working' || state === 'asking';
export const isClosed = (state: TaskState) => state === 'accepted' || state === 'discarded';

type Choice = Omit<NewTask, 'text' | 'check' | 'card'>;

/**
 * What was chosen last in a project. Pushing, and an agent that asks for
 * nothing, are decided anew for every task.
 */
const USUAL = { permission: 'auto', tree: false, push: false, model: null } as const;
const remembered = (project: Project, agent: Choice['agent']): Choice => {
  const text = localStorage.getItem(`owo-task-${project.id}`);
  const last: Choice = { ...USUAL, agent, ...(text ? (JSON.parse(text) as Partial<Choice>) : {}), push: false };
  return last.permission === 'full' ? { ...last, permission: USUAL.permission } : last;
};

/** The tasks of a project, and the one that is shown. */
export function useTasks(project: Project) {
  const { changeProject, permit, settings } = useShell();
  const { busy, run } = useAction();
  const base = `/projects/${project.id}/tasks`;
  const list = useResource(base, () => api.get<TaskSummary[]>(base), 3000, sameContent);
  const [chosen, choose] = useState<string | null>(null);
  const [draft, setDraft] = useKept<{ text: string; card: Card | null }>(`task:${project.id}`, { text: '', card: null });
  const { text } = draft;
  const [writing, setWriting] = useState(text !== '');
  const usual = () => remembered(project, settings.default_agent ?? 'codex');
  const [choice, setChoice] = useState(usual);
  const change = (part: Partial<Choice>) => {
    const next = { ...choice, ...part };
    setChoice(next);
    localStorage.setItem(`owo-task-${project.id}`, JSON.stringify(next));
  };
  const [checks, setChecks] = useState(project.check !== null);
  const [check, setCheck] = useState<TaskCheck>(project.check ?? { command: '', rounds: 2 });
  const take = useCallback(() => {
    const handover = takeHandover(project.id);
    if (!handover) return;
    if (handover.task) {
      choose(handover.task);
      setWriting(false);
      return;
    }
    setDraft({ text: handover.text ?? '', card: handover.card ?? null });
    setWriting(true);
  }, [project.id, setDraft]);
  useEffect(take, [take]);
  useHandover(project.id, take);
  /** The check is switched on, and nobody has said which. A plan is not checked. */
  const lacksCheck = checks && choice.permission !== 'plan' && !check.command.trim();
  const begin = () =>
    run('begin', async () => {
      if (lacksCheck) return;
      const wanted = checks && check.command.trim() ? check : null;
      const task = await permit(project, () => api.post<Task>(base, { ...choice, text, check: wanted, card: draft.card?.id ?? null }));
      if (!task) return;
      // From here on it exists. What follows can fail, but nobody should have a
      // reason to start it a second time.
      const given = draft.card;
      setDraft({ text: '', card: null });
      setChoice(usual());
      setWriting(false);
      choose(task.id);
      await list.reload();
      // Remembered for the project, like the way to work.
      if (!sameContent(wanted, project.check)) await changeProject(project, { check: wanted });
      if (given && given.stage !== 'doing') {
        const { title, note } = given;
        await api.put(`/projects/${project.id}/board/cards/${given.id}`, { title, note, stage: 'doing' });
      }
    });
  const all = list.data ?? [];
  const current = all.find((task) => task.id === chosen) ?? all[0];
  // The list begins with what has changed last. What is shown must not follow
  // that: somebody may be writing, or about to allow something.
  const newest = all[0]?.id;
  const isThere = all.some((task) => task.id === chosen);
  // A task that has just begun is not in the list yet. One that was is gone.
  const seenThere = useRef<string | null>(null);
  useEffect(() => {
    if (isThere) seenThere.current = chosen;
    else if (newest && (chosen === null || seenThere.current === chosen)) choose(newest);
  }, [newest, chosen, isThere]);
  return {
    project,
    list,
    all,
    current,
    choose: (id: string) => {
      choose(id);
      setWriting(false);
    },
    /** Without any task, the first one is what the user came for. */
    writing: writing || (list.data !== undefined && !all.length),
    setWriting,
    text,
    setText: (text: string) => setDraft((old) => ({ ...old, text })),
    choice,
    change,
    checks,
    setChecks,
    check,
    setCheck,
    lacksCheck,
    begin,
    busy: busy !== null,
  };
}

export type TasksState = ReturnType<typeof useTasks>;

/** The path of something in a folder, in the way of that computer. */
const inside = (folder: string, path: string) => [folder, ...path.split('/')].join(folder.includes('\\') ? '\\' : '/');

/** One task: what happens, and what the user can do about it. */
export function useTask(project: Project, id: string, onChanged: () => Promise<void>) {
  const { t } = useI18n();
  const { ask, confirm, notify, permit } = useShell();
  const { busy, run } = useAction();
  const base = `/projects/${project.id}/tasks/${id}`;
  const [pace, setPace] = useState(1000);
  const task = useResource(base, () => api.get<Task>(base), pace, sameContent);
  const state = task.data?.state;
  const active = state !== undefined && isActive(state);
  useEffect(() => setPace(active || state === undefined ? 1000 : 5000), [active, state]);
  const [words, setWords] = useKept(`words:${id}`, '');
  const check = useSecretCheck();

  // The files are looked at when the agent rests, and shown to be final then.
  const open = state !== undefined && !isClosed(state);
  const changes = useResource(
    open ? `${base}/changes` : null,
    () => api.get<TaskChanges>(`${base}/changes`),
    active ? 5000 : 0,
    (old, fresh) => sameContent(old.files, fresh.files) && old.now === fresh.now,
  );
  useEffect(() => {
    if (state === undefined || active) return;
    announce(project.id);
    announceUsage();
  }, [project.id, state, active]);

  // Each step can have changed something. What is on screen stays until the
  // answer is there, or the files would flash.
  const { reload: look } = changes;
  const step = task.data && `${state} ${task.data.steps.length}`;
  const looked = useRef(step);
  useEffect(() => {
    if (open && looked.current !== undefined && looked.current !== step) void look();
    looked.current = step;
  }, [open, step, look]);

  // The list asks less often. Without this it says "working" for some seconds next to a task that is ready.
  const seen = useRef(state);
  useEffect(() => {
    if (seen.current !== undefined && state !== undefined && seen.current !== state) void onChanged();
    seen.current = state;
  }, [state, onChanged]);

  const { reload } = task;
  const after = useCallback(async () => {
    await Promise.all([reload(), onChanged()]);
  }, [reload, onChanged]);
  const act = (name: string, work: () => Promise<unknown>) => run(name, () => work().finally(after));

  /** Other repositories in the folder of the task. They go with it, and no branch or backup has them. */
  const others = async (): Promise<string[]> => (task.data?.tree ? api.get(`${base}/repositories`) : []);
  /** The same for work in submodules that was not pushed. */
  const losses = async (): Promise<Loss[]> => (task.data?.tree ? api.get(`${base}/submodules`) : []);

  const accept = () =>
    act('accept', async () => {
      const tree = task.data?.tree;
      let message = '';
      let accepted: string[] = [];
      let ignored: Loss[] = [];
      if (tree) {
        for (let found = await others(); found.length; found = await others()) {
          const moved = await confirm({
            title: t('task.others_title'),
            lines: [t('task.others_text'), t('task.others_way')],
            // The whole path, because the user has to go there.
            items: found.map((name) => inside(tree.folder, name)),
            confirm: t('task.others_moved'),
          });
          if (!moved) return;
        }
        const shown = (loss: Loss) => describeLoss(t, { ...loss, path: inside(tree.folder, loss.path) });
        for (let found = await losses(); found.length; found = await losses()) {
          const open = found.filter((loss) => loss.commits || loss.files || loss.backups);
          // Nobody can push what Git ignores, so this is only a question.
          ignored = open.length ? [] : found;
          const go = await confirm({
            title: t(open.length ? 'task.submodules_title' : 'task.ignored_title'),
            lines: open.length ? [t('task.submodules_text'), t('task.submodules_way')] : [t('task.ignored_text')],
            items: (open.length ? open : found).map(shown),
            confirm: t(open.length ? 'task.submodules_pushed' : 'task.ignored_go'),
            danger: !open.length,
          });
          if (!go) return;
          if (!open.length) break;
        }
        const seen = await check(project, { before: 'task', task: id });
        if (!seen) return;
        accepted = seen;
        const answer = await ask({
          title: t('task.accept_title'),
          lines: [t('task.accept_text', { branch: tree.branch })],
          input: { label: t('task.message'), value: task.data!.title, lines: 3 },
          confirm: t('task.accept'),
          easy: true,
        });
        if (!answer) return;
        message = answer.text;
      }
      await api.post(`${base}/accept`, { message, accepted, submodules: ignored });
      announce(project.id);
      notify({ tone: 'ok', title: t(tree ? 'task.accepted_branch' : 'task.accepted', { branch: tree?.branch ?? '' }) });
    });
  /** Asks and takes everything back. `false` if there is something new to ask about. */
  const takeBack = async () => {
    const repositories = await others();
    const submodules = await losses();
    const files = (changes.data?.files ?? []).map((file) => file.path).filter((path) => !repositories.includes(path));
    const lists = [
      { title: t('task.others_lost'), items: repositories },
      { title: t('task.submodules_lost'), items: submodules.map((loss) => describeLoss(t, loss)) },
      { title: t('task.changes', { count: files.length }), items: files },
    ].filter(({ items }) => items.length);
    const agreed = await confirm({
      title: t('task.discard_title'),
      lines: [t(task.data?.tree ? 'task.discard_tree' : 'task.discard_text')],
      ...(repositories.length || submodules.length ? { groups: lists } : { items: changes.data && files }),
      confirm: t('task.discard'),
      danger: true,
    });
    if (!agreed) return true;
    try {
      await api.post(`${base}/discard`, { repositories, submodules });
    } catch (error) {
      if (['task_holds_repositories', 'task_holds_submodules'].includes(toApiError(error).code)) return false;
      throw error;
    }
    announce(project.id);
    notify({ tone: 'ok', title: t('task.discarded') });
    return true;
  };
  const discard = () =>
    act('discard', async () => {
      let done = false;
      while (!done) done = await takeBack();
    });
  return {
    task,
    active,
    changes,
    busy,
    words,
    setWords,
    say: () =>
      act('say', async () => {
        if (await permit(project, () => api.post<Task>(`${base}/say`, { text: words }))) setWords('');
      }),
    answer: (request: string, allow: boolean) =>
      act(`${request} ${allow}`, () => api.post(`${base}/answer`, { request, allow })),
    stop: () => act('stop', () => api.post(`${base}/stop`)),
    accept,
    discard,
    remove: () => act('remove', () => api.remove(base)),
    /** Collects a remark on a line for the next message. */
    remark: async (path: string, line: number) => {
      const answer = await ask({
        title: t('task.remark_title', { path, line }),
        lines: [],
        input: { label: t('task.remark'), value: '', lines: 3 },
        confirm: t('task.remark_add'),
        easy: true,
      });
      if (answer?.text) setWords((old) => `${old ? `${old.trimEnd()}\n` : ''}${path}:${line} ${answer.text}`);
    },
  };
}

export type TaskControl = ReturnType<typeof useTask>;

/** What a task did to one file. */
export function useTaskDiff(project: Project, task: string, changes: TaskChanges | undefined, path: string | null) {
  const file = changes?.files.find((item) => item.path === path) ?? changes?.files[0];
  const base = `/projects/${project.id}/tasks/${task}/diff`;
  const diff = useResource(
    changes && file ? `${base} ${changes.now} ${file.path}` : null,
    () => api.get<FileDiff>(base, { now: changes!.now, path: file!.path, old_path: file!.old_path }),
    0,
  );
  return { file, diff };
}
