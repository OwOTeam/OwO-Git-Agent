import { useEffect, useReducer, useRef, useState } from 'react';
import { api, toApiError } from '../api/client';
import type { Step, Submodule, Turn, Updated, Walk } from '../api/submodules';
import type { Project, Status } from '../api/types';
import { useI18n } from '../i18n';
import { announce, useChanged } from '../lib/changed';
import { asSeen, hasWork, hurdleOf, isBehind } from '../lib/submodules';
import { sameContent, useResource } from '../lib/useResource';
import { useAction, useShell } from './shell';
import { useTools } from './tools';
import { useWatched } from './transfers';

/** While something has to be done. It can also be done in a terminal. */
const EVERY = 15_000;

export const at = (project: Project) => `/projects/${project.id}/submodules`;
const load = (project: Project) => () => api.get<Submodule[]>(at(project));

/** Enough of the number of a commit to recognise it. */
export const shortened = (commit: string | null) => commit?.slice(0, 8) ?? '—';

export function useSubmodules(project: Project) {
  const list = useResource(at(project), load(project), 0, sameContent);
  useChanged(project.id, list.reload);
  return list;
}

/** The commits between the two that the project notes, as far as they are here. `task`: in its folder. */
export function useWalk(project: Project, { path, from, to }: Step, task?: string) {
  const wanted = from && to && from !== to ? { path, from, to, task } : null;
  return useResource(wanted && JSON.stringify([project.id, wanted]), () => api.get<Walk>(`${at(project)}/commits`, { ...wanted }));
}

/** Tells when submodules no longer fit, for example after a pull. */
export function useSubmoduleBar(project: Project, status: Status | undefined) {
  const { open } = useTools();
  const [watching, setWatching] = useState(false);
  const [, redraw] = useReducer((count: number) => count + 1, 0);
  const key = status?.submodules ? at(project) : null;
  const { data, reload } = useResource(key, load(project), watching ? EVERY : 0, sameContent);
  useChanged(project.id, reload);

  // Looking at all of them is work, so only when they can be different.
  const all = status && [...status.staged, ...status.unstaged].filter((file) => file.submodule);
  const mark = status && JSON.stringify([status.head, all]);
  const last = useRef(mark);
  useEffect(() => {
    const before = last.current;
    last.current = mark;
    if (before !== undefined && before !== mark) void reload();
  }, [mark, reload]);

  // What cannot be downloaded at all is said in the list, and not every time.
  const behind = (data ?? []).filter((one) => isBehind(one) && !one.problem);
  const some = behind.length > 0;
  useEffect(() => setWatching(some), [some]);

  const place = `owo-submodules-${project.id}`;
  const now = behind.map(({ path, noted, open }) => `${path} ${noted} ${open}`).join('\n');
  const missing = behind.filter(({ standing }) => standing.is === 'missing').length;
  return {
    missing,
    moved: behind.length - missing,
    hidden: !some || sessionStorage.getItem(place) === now,
    update: () => open({ kind: 'update_submodules', project, paths: null }),
    /** Until another commit is noted or open, or the window is opened again. */
    later: () => {
      sessionStorage.setItem(place, now);
      redraw();
    },
  };
}

/** Shows what an update does and whom it contacts, and carries it out. */
export function useUpdateSubmodules(project: Project, paths: string[] | null, back: boolean) {
  const { t } = useI18n();
  const { notify } = useShell();
  const { open, close } = useTools();
  const { busy, run } = useAction();
  const watched = useWatched();
  const list = useSubmodules(project);
  const showing = useRef(true);
  useEffect(() => {
    showing.current = true;
    return () => { showing.current = false; };
  }, []);
  const [changed, setChanged] = useState(false);
  const [failed, setFailed] = useState<Updated[]>([]);
  const chosen = (list.data ?? []).filter((one) => (paths ? paths.includes(one.path) : isBehind(one)));
  const ready = chosen.filter((one) => !hurdleOf(one) && hasWork(one));
  const contacts = ready.flatMap(({ contact, offered, address }) => (contact ? [(offered ?? address)!.host] : []));
  const leave = () => {
    showing.current = false;
    if (back) open({ kind: 'submodules', project });
    else close();
  };

  const go = () =>
    run('update', async () => {
      setChanged(false);
      try {
        const { result: done } = await watched(project, 'submodule', () =>
          api.post<Updated[]>(`${at(project)}/update`, { submodules: ready.map(asSeen) }),
        );
        const bad = done.filter(({ error }) => error);
        await announce(project.id);
        if (bad.length) {
          if (showing.current) {
            setFailed(bad);
          } else {
            notify({
              tone: 'problem',
              title: t('submodules.update_failed', { count: bad.length }),
              text: t('submodules.done', { count: done.length - bad.length }),
              detail: bad.map((one) => `${one.path} · ${t(`error.${one.error}`)}`).join('\n'),
            });
          }
          return;
        }
        const further = done.filter(({ inner }) => inner > 0).map(({ path }) => path);
        const kept = done.filter((one) => one.kept).map(({ path }) => path);
        if (showing.current) leave();
        notify({
          tone: 'ok',
          title: t('submodules.done', { count: done.length }),
          detail:
            [
              ...(kept.length ? [t('submodules.done_kept', { names: kept.join(', ') })] : []),
              ...(further.length ? [t('submodules.done_inner', { names: further.join(', ') })] : []),
            ].join('\n') || undefined,
        });
      } catch (reason) {
        // Nothing was done: the project or an address is not what was shown.
        if (toApiError(reason).code !== 'git_state_changed' || !showing.current) throw reason;
        await list.reload();
        setChanged(true);
      }
    });
  return {
    list,
    ready,
    stuck: chosen.filter(hurdleOf),
    failed,
    changed,
    hosts: [...new Set(contacts)],
    busy: busy !== null,
    go,
    leave,
  };
}

/**
 * Asks before a commit takes submodules back. Gives the ids that the user
 * accepted, or null if there should be no commit. The service checks as well.
 */
export function useTurnCheck() {
  const { t } = useI18n();
  const { ask } = useShell();
  const { open } = useTools();
  const say = ({ path, from, to, standing }: Turn) => {
    if (standing.is === 'older') return t('submodules.turn_older', { path, count: standing.by });
    if (standing.is === 'apart') return t('submodules.turn_apart', { path, count: standing.missing });
    return t('submodules.turn_unknown', { path, from: shortened(from), to: shortened(to) });
  };
  return async (project: Project, status: Status): Promise<string[] | null> => {
    if (!status.submodules && !status.staged.some((file) => file.submodule)) return [];
    const turns = await api.get<Turn[]>(`${at(project)}/turns`);
    if (!turns.length) return [];
    const answer = await ask({
      title: t('submodules.turn_title'),
      lines: [t('submodules.turn_text')],
      groups: [{ title: t('submodules.turn_what'), items: turns.map(say) }],
      options: [
        { id: 'update', label: t('submodules.turn_update'), hint: t('submodules.turn_update_hint') },
        { id: 'commit', label: t('submodules.turn_commit'), hint: t('submodules.turn_commit_hint') },
      ],
      confirm: t('common.next'),
    });
    if (!answer) return null;
    if (answer.option === 'commit') return turns.map(({ id }) => id);
    const paths = turns.map(({ path }) => path);
    await api.post(`/projects/${project.id}/unstage`, { paths });
    await announce(project.id);
    open({ kind: 'update_submodules', project, paths });
    return null;
  };
}
