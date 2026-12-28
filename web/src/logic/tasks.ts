import { useCallback, useEffect, useRef, useState } from 'react';
import { api, toApiError } from '../api/client';
import type { Loss } from '../api/submodules';
import type { AgentModel, Board, Card, IgnoredFiles, NewTask, Plan, Project, Task, TaskCheck, TaskChanges, TaskState, TaskSummary, FileDiff } from '../api/types';
import { useI18n } from '../i18n';
import { inherited, lacksName } from '../lib/agentModels';
import { announce, announceUsage } from '../lib/changed';
import { useKept } from '../lib/kept';
import { heldCard, seenBoard } from '../lib/numbering';
import { sameContent, useResource } from '../lib/useResource';
import { cardRequests } from './cardRequests';
import { takeHandover, useHandover } from './handover';
import { useSecretCheck } from './secrets';
import { describeLoss } from '../lib/submodules';
import { useAction, useShell } from './shell';
import { usePlans } from './plans';
import { refreshOnReserve, useTaskReserve } from './reserve';

export const isActive = (state: TaskState) => state === 'working' || state === 'asking';
export const isClosed = (state: TaskState) => state === 'accepted' || state === 'discarded';

type Choice = Omit<NewTask, 'text' | 'check' | 'card' | 'model' | 'seen_model'>;

/**
 * What was chosen last in a project. Pushing, and an agent that asks for
 * nothing, are decided anew for every task.
 */
const USUAL = { permission: 'auto', tree: false, push: false } as const;
export const forTask = (choice: Choice): Choice => choice.permission === 'plan' ? { ...choice, tree: false, push: false } : choice;
const remembered = (project: Project, agent: Choice['agent']): Choice => {
  const text = localStorage.getItem(`owo-task-${project.id}`);
  // Earlier versions have noted more.
  const { agent: used, permission, tree } = { ...USUAL, agent, ...(text ? (JSON.parse(text) as Partial<Choice>) : {}) };
  const last: Choice = { agent: used, permission, tree, push: false };
  return last.permission === 'full' ? { ...last, permission: USUAL.permission } : forTask(last);
};

export function agentIssue(agent?: Pick<Plan, 'installed' | 'checked_at' | 'signed_in' | 'gateway' | 'error'>) {
  if (agent && !agent.installed) return 'plan.missing_text';
  return agent?.checked_at && !agent.signed_in && !agent.gateway && !agent.error ? 'plan.signed_out' : null;
}
type Draft = { text: string; card: Card | null; prefilled?: boolean };
const blank: Draft = { text: '', card: null };
/** A file line can get another card's id after a scan. Only restore an unambiguous match. */
export function resumeDraft(old: Draft[], incoming: Draft): Draft[] {
  const { card } = incoming;
  const matches = ({ card: other }: Draft) => card && other && (card.line
    ? other.line?.path === card.line.path && ((other.id === card.id && other.line.file === card.line.file) ||
      (other.line.alone && card.line.alone && other.line.text === card.line.text))
    : !other.line && other.id === card.id);
  const kept = old.find(matches);
  return [kept && !kept.prefilled ? { card, text: kept.text } : incoming, ...old.filter((one) => one.card && !one.prefilled && !matches(one))];
}

// A late reply must not erase edits made after the request was sent.
export function sentDraft(old: Draft[], draft: Draft) {
  return old[0] === draft && old.length > 1 ? [blank, ...old.slice(1)] : old.filter((one) => one !== draft);
}

/** The tasks of a project, and the one that is shown. */
export function useTasks(project: Project) {
  const { t } = useI18n();
  const { changeProject, notify, permit, settings, reloadSettings, reloadProjects } = useShell();
  const { busy, run } = useAction();
  const base = `/projects/${project.id}/tasks`;
  const list = useResource(base, () => api.get<TaskSummary[]>(base), 3000, sameContent);
  const [chosen, choose] = useState<string | null>(null);
  const [drafts, setDrafts] = useKept<Draft[]>(`task:${project.id}`, []);
  const draft = drafts[0] ?? blank;
  const { text } = draft;
  const [writing, setWriting] = useState(!!draft.card || !!text);
  const usual = () => remembered(project, settings.default_agent ?? 'codex');
  const [choice, setChoice] = useState(usual);
  const reserve = useTaskReserve(choice.agent);
  const plans = usePlans();
  const agent = plans.data?.find((one) => one.agent === choice.agent);
  const missing = agentIssue(agent);
  /** Only for this task. What should count for longer is saved for the project. */
  const [model, setModel] = useState<AgentModel | null>(null);
  const change = (part: Partial<Choice>) => {
    const next = forTask({ ...choice, ...part });
    // Each agent has models of its own.
    if (next.agent !== choice.agent) setModel(null);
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
    setDrafts((old) => resumeDraft(old, { text: handover.text ?? '', card: handover.card ?? null, prefilled: true }));
    setWriting(true);
  }, [project.id, setDrafts]);
  useEffect(take, [take]);
  useHandover(project.id, take);
  /** The check is switched on, and nobody has said which. A plan is not checked. */
  const lacksCheck = checks && choice.permission !== 'plan' && !check.command.trim();
  const lacksModel = lacksName(model);
  /** The model without a choice for this task. */
  const nextOf = (agent: Choice['agent']) => inherited(agent, project.agent_models, settings.agent_models);
  const blocked = !text.trim() || lacksCheck || lacksModel || !!reserve || !!missing || plans.loading;
  const begin = () =>
    run('begin', async () => {
      if (blocked) return;
      const wanted = checks && check.command.trim() ? check : null;
      const wish: NewTask = {
        ...choice, model, text, seen_model: model ? null : nextOf(choice.agent).model,
        check: choice.permission === 'plan' ? null : wanted,
        card: draft.card?.id ?? null,
      };
      const task = await permit(project, () => api.post<Task>(base, wish, draft.card ? seenBoard(draft.card) : {})).catch(async (error) => {
        // Another window has decided something else. It is shown before anybody starts again.
        if (toApiError(error).code === 'agent_model_changed') await Promise.all([reloadSettings(), reloadProjects()]);
        // The next try begins from the card as it is now, or says that it has none.
        if (toApiError(error).code === 'file_changed' && draft.card) {
          const { card } = heldCard(await api.get<Board>(`/projects/${project.id}/board`), draft.card);
          setDrafts((old) => old.map((one) => one === draft ? { ...one, card } : one));
          if (!card) notify({ tone: 'attention', title: t('task.card_lost') });
        }
        return refreshOnReserve(error);
      });
      if (!task) return;
      // From here on it exists. What follows can fail, but nobody should have a
      // reason to start it a second time.
      const given = draft.card;
      setDrafts((old) => sentDraft(old, draft));
      setChoice(usual());
      setModel(null);
      setWriting(false);
      choose(task.id);
      await list.reload();
      // Remembered for the project, like the way to work.
      if (choice.permission !== 'plan' && !sameContent(wanted, project.check)) await changeProject(project, { check: wanted });
      if (given && given.stage !== 'doing') {
        const { title, note } = given;
        await cardRequests(project.id).put(given, '', { title, note, stage: 'doing' });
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
    project, list, all, current,
    choose: (id: string) => {
      choose(id);
      setWriting(false);
    },
    /** Without any task, the first one is what the user came for. */
    writing: writing || (list.data !== undefined && !all.length),
    setWriting,
    text,
    setText: (text: string) => setDrafts((old) => !text && !draft.card && old.length <= 1 ? [] : [{ card: draft.card, text }, ...old.slice(1)]),
    missing, blocked,
    choice, reserve, change,
    model, setModel, nextOf, lacksModel,
    checks, setChecks, check, setCheck, lacksCheck,
    begin,
    busy: busy !== null,
  };
}

export type TasksState = ReturnType<typeof useTasks>;

/** Refused, because by now there is something in the folder that nobody was asked about. */
const isUnseen = (error: unknown) =>
  ['task_holds_repositories', 'task_holds_submodules', 'task_holds_ignored'].includes(toApiError(error).code);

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
  const reserve = useTaskReserve(task.data?.agent);
  const state = task.data?.state;
  const active = state !== undefined && isActive(state);
  useEffect(() => setPace(active || state === undefined ? 1000 : 5000), [active, state]);
  const [words, setWords] = useKept(`words:${id}`, '');
  /** Another model for what is said next. Null goes on with the one so far. */
  const [model, setModel] = useState<AgentModel | null>(null);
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
  /** And for files that Git ignores, such as a key that somebody has written down. */
  const ignored = async (): Promise<IgnoredFiles> =>
    task.data?.tree ? api.get(`${base}/ignored`) : { paths: [], total: 0, state: '' };
  const named = ({ paths, total }: IgnoredFiles) =>
    total > paths.length ? [...paths, t('task.ignored_more', { count: total - paths.length })] : paths;

  /** Asks and takes the result over. `false` if there is something new to ask about. */
  const takeOver = async (draft: { message: string; accepted: string[] }) => {
    const tree = task.data?.tree;
    let submodules: Loss[] = [];
    let files: IgnoredFiles | undefined;
    if (tree) {
      for (let found = await others(); found.length; found = await others()) {
        const moved = await confirm({
          title: t('task.others_title'),
          lines: [t('task.others_text'), t('task.others_way')],
          // The whole path, because the user has to go there.
          items: found.map((name) => inside(tree.folder, name)),
          confirm: t('task.others_moved'),
        });
        if (!moved) return true;
      }
      const shown = (loss: Loss) => describeLoss(t, { ...loss, path: inside(tree.folder, loss.path) });
      const work = () => submodules.filter((loss) => loss.commits || loss.files || loss.backups);
      submodules = await losses();
      while (work().length) {
        const pushed = await confirm({
          title: t('task.submodules_title'),
          lines: [t('task.submodules_text'), t('task.submodules_way')],
          items: work().map(shown),
          confirm: t('task.submodules_pushed'),
        });
        if (!pushed) return true;
        submodules = await losses();
      }
      files = await ignored();
      // Nobody can push what Git ignores, so this is only a question.
      if (submodules.length || files.total) {
        const go = await confirm({
          title: t('task.ignored_title'),
          lines: [t('task.ignored_text')],
          // The folder stands above, because the user has to go there.
          groups: [{ title: tree.folder, items: [...submodules.map((loss) => describeLoss(t, loss)), ...named(files)] }],
          confirm: t('task.ignored_go'),
          danger: true,
        });
        if (!go) return true;
      }
      const seen = await check(project, { before: 'task', task: id }, draft.accepted);
      if (!seen) return true;
      draft.accepted = seen;
      const answer = await ask({
        title: t('task.accept_title'),
        lines: [t('task.accept_text', { branch: tree.branch })],
        input: { label: t('task.message'), value: draft.message, lines: 3 },
        confirm: t('task.accept_result'),
        easy: true,
      });
      if (!answer) return true;
      draft.message = answer.text;
    }
    try {
      await api.post(`${base}/accept`, { ...draft, submodules, ignored: files?.state ?? '' });
    } catch (error) {
      if (isUnseen(error)) return false;
      throw error;
    }
    announce(project.id);
    notify({ tone: 'ok', title: t(tree ? 'task.accepted_branch' : 'task.accepted', { branch: tree?.branch ?? '' }) });
    return true;
  };
  const accept = () =>
    act('accept', async () => {
      // What was entered stays when it has to ask again.
      const draft = { message: task.data?.title ?? '', accepted: [] };
      let done = false;
      while (!done) done = await takeOver(draft);
    });
  /** Asks and takes everything back. `false` if there is something new to ask about. */
  const takeBack = async () => {
    const repositories = await others();
    const submodules = await losses();
    const alone = await ignored();
    const files = (changes.data?.files ?? []).map((file) => file.path).filter((path) => !repositories.includes(path));
    const lists = [
      { title: t('task.others_lost'), items: repositories },
      { title: t('task.submodules_lost'), items: submodules.map((loss) => describeLoss(t, loss)) },
      { title: t('task.ignored_lost'), items: named(alone) },
      { title: t('task.changes', { count: files.length }), items: files },
    ].filter(({ items }) => items.length);
    const agreed = await confirm({
      title: t('task.discard_title'),
      lines: [t(task.data?.tree ? 'task.discard_tree' : 'task.discard_text')],
      ...(repositories.length || submodules.length || alone.total ? { groups: lists } : { items: changes.data && files }),
      confirm: t('task.discard'),
      danger: true,
    });
    if (!agreed) return true;
    try {
      await api.post(`${base}/discard`, { repositories, submodules, ignored: alone.state });
    } catch (error) {
      if (isUnseen(error)) return false;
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
    task, reserve, active, changes, busy,
    words, setWords, model, setModel,
    say: () =>
      act('say', async () => {
        if (lacksName(model) || reserve) return;
        if (model) await api.put<Task>(`${base}/model`, model);
        if (!(await permit(project, () => api.post<Task>(`${base}/say`, { text: words })).catch(refreshOnReserve))) return;
        setWords('');
        setModel(null);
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
