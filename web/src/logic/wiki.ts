import { useCallback, useMemo, useState } from 'react';
import { api, toApiError } from '../api/client';
import type { Project, Status, Wiki, WikiPage, WikiPlace } from '../api/types';
import { useI18n } from '../i18n';
import { announce } from '../lib/changed';
import { mimeOf } from '../lib/formats';
import { sameContent, useResource } from '../lib/useResource';
import { around, findPage, placeOf, steadyLinks } from '../lib/wiki';
import { addToOpen } from './adding';
import { someOf } from './agree';
import { readFile } from './content';
import { hasDraft, useText } from './files';
import { usePush } from './push';
import { useRehearsed } from './rehearsed';
import { useSecretCheck } from './secrets';
import { useAction, useShell } from './shell';
import { useWatched } from './transfers';

const PLACE_KEY = 'owo-wiki-place:';

export const wikiKey = (project: Project, place: WikiPlace, path: string) => `wiki:${project.id}:${place}:${path}`;

/** The pages of a wiki, what is not committed yet, and the way to GitHub. */
export function useWiki(project: Project, status: Status, refresh: () => Promise<void>, onChanged: () => Promise<void>) {
  const { t } = useI18n();
  const { confirm, notify, fail, changeProject } = useShell();
  const check = useSecretCheck();
  const rehearse = useRehearsed(project);
  const push = usePush(project);
  const watched = useWatched();
  const { busy, run } = useAction();
  const base = `/projects/${project.id}/wiki`;
  const [place, setPlace] = useState<WikiPlace>(() =>
    localStorage.getItem(PLACE_KEY + project.id) === 'github' ? 'github' : 'project',
  );
  const wiki = useResource(
    `${project.id}:${place}:${project.wiki}`,
    () => api.get<Wiki>(base, { place }),
    10_000,
    sameContent,
  );
  const [chosen, choose] = useState<string | null>(null);
  const [creating, setCreating] = useState<string | null>(null);
  const [message, setMessage] = useState<string | null>(null);
  const { data } = wiki;
  const pages = data?.pages ?? [];
  // Pages link to other files of the project, too.
  const files = useResource(
    place === 'project' ? project.id : null,
    () => api.get<{ files: string[]; truncated: boolean }>(`/projects/${project.id}/files`),
    15_000,
    sameContent,
  );
  /** Another object whenever a link may lead somewhere else. */
  const lists = useMemo(
    () => ({ project: place === 'project' && data ? around(data.folder, files.data) : null }),
    [place, data, files.data],
  );
  const [links] = useState(steadyLinks);
  const special = (kind: WikiPage['kind']) => pages.find((page) => page.kind === kind);
  const page = pages.find((item) => item.path === chosen) ?? special('home') ?? pages.find((item) => item.kind === 'page');
  const reload = async () => {
    announce(project.id);
    await wiki.reload();
  };
  const open = (path: string) => {
    choose(path);
    setCreating(null);
  };
  const read = async (path: string) => new Blob([await api.bytes(`${base}/file`, { place, path })], { type: mimeOf(path) });
  /** A picture that a page mentions. It may lie elsewhere in the project. */
  const folder = data?.folder ?? '';
  const picture = useCallback(
    async (from: string, address: string) => {
      const { whole, inside } = placeOf(folder, from, address);
      const beside = () => (place === 'project' && whole ? readFile(project, { path: whole, place: 'folder' }) : null);
      if (inside === null) return beside();
      return address.startsWith('/') ? read(inside).catch(beside) : read(inside);
    },
    [project.id, place, folder],
  );

  // Names of what changed say more than "update wiki".
  const names = (data?.changed ?? []).map((path) => path.slice(path.lastIndexOf('/') + 1).replace(/\.\w+$/, ''));
  const suggestion = t('wiki.message', { pages: names.slice(0, 3).join(', ') + (names.length > 3 ? '…' : '') });
  const words = message ?? suggestion;
  /** Where the wiki lies if both sides changed the same place. */
  const [conflict, setConflict] = useState<string | null>(null);
  /** What the user agreed to when they committed is part of it. */
  const sync = async (committed?: { accepted: string[] }): Promise<boolean> => {
    setConflict(null);
    const accepted = await check(project, { before: 'push_wiki' }, committed?.accepted);
    if (!accepted) return false;
    const send = (headers?: Record<string, string>) => api.post(`${base}/sync`, { accepted }, headers);
    try {
      // Getting it for the first time changes nothing the user has.
      if (!data?.here && !committed) {
        await watched(project, 'wiki', () => send());
        return true;
      }
      if (committed) {
        await send();
        return true;
      }
      const both = Boolean(data?.ahead && data.behind);
      const done = await rehearse({
        plan: { does: 'sync_wiki' },
        question: {
          title: t('wiki.sync_title'),
          lines: [t(both ? 'wiki.sync_both' : 'wiki.sync_text')],
          confirm: t('wiki.sync'),
        },
        nothing: t('wiki.synced'),
        act: send,
      });
      return done !== null;
    } catch (reason) {
      const error = toApiError(reason);
      if (error.code !== 'wiki_conflict') throw reason;
      setConflict(error.detail);
      return false;
    } finally {
      await wiki.reload();
    }
  };
  return {
    wiki,
    place,
    setPlace: (next: WikiPlace) => {
      localStorage.setItem(PLACE_KEY + project.id, next);
      setPlace(next);
      choose(null);
      setCreating(null);
      setMessage(null);
    },
    pages: pages.filter((item) => item.kind === 'home' || item.kind === 'page'),
    sidebar: special('sidebar'),
    footer: special('footer'),
    page,
    open,
    read,
    picture,
    busy,
    reload,
    isChanged: (path: string) => data?.changed.includes(path) || hasDraft(wikiKey(project, place, path)),
    link: (from: string) =>
      links(from, lists, (address) => findPage(address, from, pages, data?.url ?? null, lists.project)),
    chooseFolder: (folder: string) =>
      run({ name: 'folder', project, operation: t('wiki.folder') }, () => changeProject(project, { wiki: folder })),
    /** Name of the page that is being created, or null. */
    creating,
    startCreating: (name = '') => setCreating(name),
    setName: setCreating,
    stopCreating: () => setCreating(null),
    create: (name: string) =>
      run({ name: 'create', project, operation: t('wiki.create') }, async () => {
        const title = name.trim().split('/').at(-1)!.replace(/\.\w+$/, '');
        const text = /\.html?$/i.test(name) ? `<h1>${title}</h1>\n<p></p>\n` : `# ${title}\n`;
        const { path } = await api.post<{ path: string }>(`${base}/pages`, { place, name, text });
        await reload();
        open(path);
      }),
    rename: (from: WikiPage, name: string) =>
      run({ name: 'rename', project, operation: t('wiki.rename') }, async () => {
        const { path } = await api.post<{ path: string }>(`${base}/pages/rename`, { place, path: from.path, name });
        await reload();
        open(path);
      }),
    remove: async (item: WikiPage) => {
      const agreed = await confirm({
        title: t('wiki.delete_title', { page: item.title }),
        lines: [t('wiki.delete_text')],
        confirm: t('wiki.delete'),
        danger: true,
      });
      if (!agreed) return;
      await run({ name: 'delete', project, operation: t('wiki.delete') }, async () => {
        const text = await (await read(item.path)).text();
        await api.post(`${base}/pages/delete`, { place, path: item.path, text });
        choose(null);
        await reload();
        const undo = () => api.post(`${base}/pages`, { place, name: item.path, text }).then(reload);
        notify({
          tone: 'ok',
          title: t('wiki.deleted', { page: item.title }),
          action: { label: t('common.undo'), run: () => void undo().catch((error) => fail(error, undefined, { project: project.name, operation: t('common.undo') })) },
        });
      });
    },
    message: words,
    setMessage,
    canCommit: Boolean(data?.changed.length) && words.trim() !== '',
    /** A wiki on GitHub is there to be read, so it is sent right away. */
    commit: () =>
      run({ name: 'commit', project, operation: t('wiki.commit') }, async () => {
        const accepted = await check(project, { before: 'commit_wiki', place });
        if (!accepted) return;
        const publish = place === 'github';
        const done = await rehearse({
          plan: { does: 'commit_wiki', place, message: words },
          question: {
            title: t(publish ? 'wiki.publish_title' : 'wiki.commit_title'),
            lines: [t(publish ? 'wiki.publish_text' : 'wiki.commit_text')],
            groups: [{ title: t('wiki.pages'), items: someOf(data?.changed ?? []) }],
            confirm: t(publish ? 'wiki.commit_and_publish' : 'wiki.commit'),
            easy: !publish,
          },
          act: (headers) => api.post(`${base}/commit`, { place, message: words, accepted }, headers),
        });
        if (!done) return;
        setMessage(null);
        await reload();
        if (publish) {
          if (await sync({ accepted })) notify({ tone: 'ok', title: t('wiki.published') });
          return;
        }
        const pushAll = () => push().finally(refresh);
        const pushed = (done: unknown) => done && notify({ tone: 'ok', title: t('sync.pushed') });
        notify({
          tone: 'ok',
          title: t('wiki.committed'),
          action: status.branch && data?.on_github ? {
            label: t('sync.push'),
            sync: { project: project.id, kind: 'push' },
            run: () => void pushAll().then(pushed, fail),
          } : undefined,
        });
      }),
    sync: () =>
      run({ name: 'sync', project, operation: t('wiki.sync') }, async () => {
        if (await sync()) notify({ tone: 'ok', title: t('wiki.synced') });
      }),
    conflict,
    /** The wiki becomes a project, with all tools for a conflict. */
    openAsProject: () =>
      run({ name: 'project', project, operation: t('wiki.open_as_project') }, async () => {
        await addToOpen(conflict!);
        setConflict(null);
        await onChanged();
      }),
  };
}

export type WikiState = ReturnType<typeof useWiki>;

export function useWikiText(project: Project, state: WikiState, page: WikiPage) {
  const base = `/projects/${project.id}/wiki`;
  const { place } = state;
  return useText(
    {
      project,
      key: wikiKey(project, place, page.path),
      read: () => state.read(page.path),
      save: (old, fresh) => api.put(`${base}/pages`, { place, path: page.path, old, new: fresh }),
    },
    state.reload,
  );
}

/** Reads a small page once, such as the list of contents. */
export function useWikiPart(project: Project, state: WikiState, page: WikiPage | undefined) {
  const version = state.isChanged(page?.path ?? '') ? 'changed' : '';
  const key = page ? `${wikiKey(project, state.place, page.path)}:${version}` : null;
  const load = useMemo(() => async () => (page ? (await state.read(page.path)).text() : ''), [key]);
  return useResource(key, load, 15_000);
}
