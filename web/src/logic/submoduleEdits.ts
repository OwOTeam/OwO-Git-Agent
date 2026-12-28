import { useEffect, useState } from 'react';
import { api, toApiError, type ApiError } from '../api/client';
import { rehearsed } from '../api/forecast';
import type { Newest, Offer, Parting, Submodule } from '../api/submodules';
import type { Project } from '../api/types';
import { useI18n } from '../i18n';
import { announce } from '../lib/changed';
import { folderFrom } from '../lib/submodules';
import { useAction, useShell, type Question } from './shell';
import { at } from './submodules';
import { useTools } from './tools';
import { listed } from './trees';

/** Somebody changes the submodule all the time. Then it is better to stop and say so. */
const TRIES = 4;

const isOutdated = (reason: unknown) => toApiError(reason).code === 'git_state_changed';

/** Where an address leads, while somebody types it. Contacts nobody. */
function useOffer(project: Project, typed: string, path?: string) {
  const url = typed.trim();
  const [found, setFound] = useState<{ url: string; offer?: Offer; error?: ApiError } | null>(null);
  const [round, setRound] = useState(0);
  const base = at(project);
  useEffect(() => {
    if (!url) return;
    let over = false;
    const timer = setTimeout(() => {
      api.post<Offer>(`${base}/address/look`, { url, path }).then(
        (offer) => over || setFound({ url, offer }),
        (reason) => over || setFound({ url, error: toApiError(reason) }),
      );
    }, 150);
    return () => {
      over = true;
      clearTimeout(timer);
    };
  }, [base, url, path, round]);
  const now = found?.url === url ? found : null;
  return { offer: now?.offer, error: now?.error, again: () => setRound((round) => round + 1) };
}

/** Another repository for the project. It is downloaded and staged. */
export function useNewSubmodule(project: Project, back: boolean) {
  const { t } = useI18n();
  const { notify } = useShell();
  const { open, close } = useTools();
  const { busy, run } = useAction();
  const [url, setUrl] = useState('');
  const [own, setOwn] = useState<string | null>(null);
  const [branch, setBranch] = useState('');
  const [changed, setChanged] = useState(false);
  const { offer, error, again } = useOffer(project, url);
  const folder = own ?? folderFrom(url);
  const leave = () => (back ? open({ kind: 'submodules', project }) : close());
  const add = () =>
    run({ name: 'add', project, operation: t('submodules.add') }, async () => {
      setChanged(false);
      const wanted = { url: url.trim(), seen: offer!.address!.url, path: folder.trim(), branch: branch.trim() || null };
      try {
        const { path } = await api.post<{ path: string }>(`${at(project)}/add`, wanted);
        await announce(project.id);
        open({ kind: 'submodules', project });
        notify({ tone: 'ok', title: t('submodules.added', { path }), detail: t('submodules.added_text') });
      } catch (reason) {
        if (!isOutdated(reason)) throw reason;
        again();
        setChanged(true);
      }
    });
  return {
    url,
    setUrl,
    folder,
    setFolder: setOwn,
    branch,
    setBranch,
    offer,
    error,
    again,
    changed,
    ready: Boolean(offer?.address && folder.trim()),
    busy: busy !== null,
    add,
    leave,
  };
}

/** Another address for a submodule that is there. Everybody gets it with the next commit. */
export function useSubmoduleAddress(project: Project, one: Submodule) {
  const { t } = useI18n();
  const { notify } = useShell();
  const { open } = useTools();
  const { busy, run } = useAction();
  const [url, setUrl] = useState('');
  const [changed, setChanged] = useState(false);
  const { offer, error, again } = useOffer(project, url, one.path);
  const leave = () => open({ kind: 'submodules', project });
  const same = url.trim() === one.declared;
  const save = () =>
    run({ name: 'save', project, operation: t('submodules.address_change') }, async () => {
      setChanged(false);
      try {
        await api.put(`${at(project)}/address`, { path: one.path, url: url.trim(), seen: offer!.address!.url });
        await announce(project.id);
        leave();
        notify({ tone: 'ok', title: t('submodules.address_changed', { path: one.path }), detail: t('submodules.address_changed_text') });
      } catch (reason) {
        if (!isOutdated(reason)) throw reason;
        again();
        setChanged(true);
      }
    });
  return { url, setUrl, offer, error, again, changed, same, ready: Boolean(offer?.address) && !same, busy: busy !== null, save, leave };
}

/** Asks the server first, shows the commits, and goes there if the user agrees. */
export function useNewest(project: Project, one: Submodule) {
  const { t } = useI18n();
  const { notify } = useShell();
  const { open } = useTools();
  const { busy, run } = useAction();
  const [newest, setNewest] = useState<Newest | null>(null);
  const leave = () => open({ kind: 'submodules', project });
  /** The list shows how it is now. */
  const orBack = async (action: () => Promise<void>) => {
    try {
      await action();
    } catch (reason) {
      if (!isOutdated(reason)) throw reason;
      leave();
      notify({ tone: 'attention', title: t('submodules.changed') });
    }
  };
  const ask = () =>
    run({ name: 'ask', project, operation: t('submodules.newest') }, () =>
      orBack(async () => {
        setNewest(await api.post<Newest>(`${at(project)}/newest`, { path: one.path, url: one.address!.url }));
        // The commits in between can be told now, in the list as well.
        await announce(project.id);
      }),
    );
  const go = () =>
    run({ name: 'go', project, operation: t('submodules.newest_go') }, () =>
      orBack(async () => {
        const { open: from, commit: to } = newest!;
        const { kept } = await api.post<{ kept: boolean }>(`${at(project)}/advance`, { path: one.path, from, to });
        await announce(project.id);
        leave();
        const detail = [t('submodules.advanced_text'), ...(kept ? [t('submodules.done_kept', { names: one.path })] : [])];
        notify({ tone: 'ok', title: t('submodules.advanced', { path: one.path }), detail: detail.join('\n') });
      }),
    );
  return { newest, busy, ask, go, leave };
}

/** Takes a submodule out of the project. Says first what would be gone. */
export function useRemoveSubmodule(project: Project) {
  const { t } = useI18n();
  const { confirm, notify } = useShell();
  const { busy, run } = useAction();
  const question = (path: string, look: Parting): Question => {
    const groups = [
      { title: t('submodules.lose_changes'), items: listed(t, look.changes) },
      { title: t('trees.lose_ignored'), items: listed(t, look.ignored, look.more_ignored) },
    ];
    return {
      title: t('submodules.remove_title', { path }),
      lines: [
        t('submodules.remove_text'),
        ...(look.unpushed ? [t('submodules.remove_unpushed', { count: look.unpushed })] : []),
      ],
      groups: groups.filter((group) => group.items.length > 0),
      confirm: t('submodules.remove'),
      danger: true,
    };
  };
  const remove = (path: string) =>
    run({ name: path, project, operation: t('submodules.remove') }, async () => {
      for (let round = 1; ; round++) {
        const look = await api.get<Parting>(`${at(project)}/farewell`, { path });
        if (!(await confirm(question(path, look)))) return;
        try {
          await api.post(`${at(project)}/remove`, { path }, rehearsed(look.seen));
          break;
        } catch (reason) {
          if (!isOutdated(reason) || round === TRIES) throw reason;
        }
      }
      await announce(project.id);
      notify({ tone: 'ok', title: t('submodules.removed', { path }), detail: t('submodules.removed_text') });
    });
  return { busy, remove };
}
