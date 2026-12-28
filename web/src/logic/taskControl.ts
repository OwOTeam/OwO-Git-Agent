import { useCallback, useEffect, useRef, useState } from 'react';
import { api, toApiError } from '../api/client';
import type { Loss } from '../api/submodules';
import type { AgentModel, IgnoredFiles, Project, Task, TaskChanges, TaskRoute } from '../api/types';
import { useI18n } from '../i18n';
import { lacksName } from '../lib/agentModels';
import { announce, announceUsage } from '../lib/changed';
import { useKept } from '../lib/kept';
import { describeLoss } from '../lib/submodules';
import { sameContent, useResource } from '../lib/useResource';
import { refreshOnReserve, useTaskReserve } from './reserve';
import { useSecretCheck } from './secrets';
import { useAction, useShell } from './shell';
import { isActive, isClosed } from './taskDrafts';
import { blockedRoute, canAdopt, resultFor, taskLabel, useTaskModels, useTaskRoute } from './taskModels';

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
  const reserve = useTaskReserve(task.data?.route ? undefined : task.data?.agent);
  const state = task.data?.state;
  const active = state !== undefined && isActive(state);
  useEffect(() => setPace(active || state === undefined ? 1000 : 5000), [active, state]);
  const [words, setWords] = useKept(`words:${id}`, '');
  /** Another model for what is said next. Null goes on with the one so far. */
  const [model, setModel] = useState<AgentModel | null>(null);
  const check = useSecretCheck();

  // The files are looked at when the agent rests, and shown to be final then.
  const open = state !== undefined && !isClosed(state);
  const catalog = useTaskModels(project, open && !active && !!task.data?.route, task.data);
  const [route, setRoute] = useState<TaskRoute | null>(null);
  const selected = route ?? task.data?.route ?? null;
  const { review, trial: lastTrial, stopTrial } = useTaskRoute(project, catalog);
  const trial = resultFor(lastTrial, selected);
  const source = catalog.sources.find((one) => one.id === selected?.provider);
  const blocked = !words.trim() || lacksName(model) || !!reserve || !!(selected &&
    (!source || blockedRoute(source, selected.model, task.data!.permission, !source.expanded, trial)));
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
      if (task.data && !canAdopt(task.data)) return;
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
  const retryTrial = () => selected && run('trial', async () => {
    await review(selected, task.data!.permission, undefined, false, true);
  });
  return {
    retryTrial,
    task, reserve, active, changes, busy, route, setRoute, selected, taskLabel, catalog, source, trial, stopTrial, blocked, canAdopt: !!task.data && canAdopt(task.data),
    words, setWords, model, setModel,
    say: () =>
      act('say', async () => {
        if (blocked) return;
        let seen_route: string | undefined;
        if (task.data?.route && model) {
          notify({ tone: 'attention', title: t('error.relay_route_required') });
          return;
        }
        if (task.data?.route) {
          const preview = await review(route ?? task.data.route, task.data.permission, route ? undefined : id, true);
          if (!preview) return;
          seen_route = preview.seen_route;
          if (route) {
            await api.put<Task>(`${base}/model`, { route, seen_route: preview.seen_route });
            setRoute(null);
          }
        } else if (model) await api.put<Task>(`${base}/model`, model);
        if (!(await permit(project, () => api.post<Task>(`${base}/say`, { text: words, seen_route })).catch(refreshOnReserve))) return;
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
