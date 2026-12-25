import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { api, toApiError } from '../api/client';
import type { CommitDetail, CommitPage, FileDiff, Project, Remote, Status } from '../api/types';
import { layoutGraph } from '../lib/graph';
import { useChanged } from '../lib/changed';
import { sameContent, useResource } from '../lib/useResource';
import { changedFile } from './content';
import { takeCommit, useGoToCommit } from './goto';
import type { HistoryParts } from './historyParts';
import { useAction } from './shell';
import { useFamily } from './trees';

/** Commits page by page, with search and the lines of the graph. */
export function useHistory(project: Project, status: Status, { all, setAll }: HistoryParts) {
  const { busy, run } = useAction();
  const [typed, setTyped] = useState('');
  const [search, setSearch] = useState('');
  const [pages, setMore] = useState<(CommitPage & { after: string }) | null>(null);
  /** A commit from the list, or one that a link led to and that may be far down. */
  const [selected, setSelected] = useState<{ id: string; linked: boolean } | null>(null);

  useEffect(() => {
    const timer = setTimeout(() => setSearch(typed.trim()), 250);
    return () => clearTimeout(timer);
  }, [typed]);

  const load = (cursor?: string | null) =>
    api.get<CommitPage>(`/projects/${project.id}/commits`, { all, search, cursor });
  // The head is part of the key: a new commit starts the list afresh.
  const key = `${project.id}:${all}:${search}:${status.head}`;
  const first = useResource(key, () => load());
  // Pages of another search, or of a list that has changed, would not fit.
  const after = `${key}:${(first.data?.commits ?? []).map((commit) => commit.id).join()}`;
  const more = pages?.after === after ? pages : null;
  const wanted = `${all} ${search}`;
  const before = useRef(wanted);
  useEffect(() => {
    if (before.current === wanted) return;
    before.current = wanted;
    setSelected((old) => (old?.linked ? null : old));
  }, [wanted]);
  /** The board belongs to the project, and all of its folders have the same commits. */
  const home = useFamily().home(project).id;
  /** Counts the commits that another view led to. */
  const [led, setLed] = useState(0);
  const take = useCallback(() => {
    const id = takeCommit(home);
    if (!id) return;
    setSelected({ id, linked: true });
    setLed((count) => count + 1);
  }, [home]);
  useEffect(take, [take]);
  useGoToCommit(home, take);
  // Tells `origin/main` from a branch whose name has a slash in it.
  const remotes = useResource(`remotes:${project.id}`, () => api.get<Remote[]>(`/projects/${project.id}/remotes`));
  const names = useMemo(() => new Set((remotes.data ?? []).map((remote) => remote.name)), [remotes.data]);
  // A branch or tag may have moved although the head stayed.
  useChanged(project.id, first.reload);

  const commits = useMemo(() => [...(first.data?.commits ?? []), ...(more?.commits ?? [])], [first.data, more]);
  // A search leaves out parents, so lines between its hits would be wrong.
  const graph = useMemo(() => (search ? null : layoutGraph(commits)), [commits, search]);
  const cursor = more ? more.next_cursor : first.data?.next_cursor;
  const loadMore = () =>
    run('more', async () => {
      try {
        const page = await load(cursor);
        setMore({ ...page, after, commits: [...(more?.commits ?? []), ...page.commits] });
      } catch (reason) {
        if (toApiError(reason).code !== 'cursor_expired') throw reason;
        // A branch moved meanwhile. The list starts again and is right.
        setMore(null);
        await first.reload();
      }
    });
  return {
    all,
    setAll,
    typed,
    setTyped,
    searching: search !== '',
    first,
    commits,
    graph,
    hasMore: Boolean(cursor),
    loadMore,
    busy,
    remotes: names,
    current:
      selected && (selected.linked || commits.some((commit) => commit.id === selected.id))
        ? selected.id
        : commits[0]?.id,
    select: (id: string) => setSelected({ id, linked: false }),
    follow: (id: string) => setSelected({ id, linked: true }),
    /** Changes when another view led to a commit, whose details then come to the front. Zero until then. */
    led,
  };
}

/** One commit with the difference of the selected file. */
export function useCommitDetail(project: Project, id: string) {
  const [path, setPath] = useState<string | null>(null);
  const base = `/projects/${project.id}/commits/${id}`;
  const detail = useResource(`${project.id}:${id}`, () => api.get<CommitDetail>(base), 0, sameContent);
  // The commit stays the same, but not the branches and tags on it.
  useChanged(project.id, detail.reload);
  const file = detail.data?.files.find((item) => item.path === path) ?? detail.data?.files[0];
  const diff = useResource(file ? `${id}:${file.path}` : null, () =>
    api.get<FileDiff>(`${base}/diff`, { path: file!.path, old_path: file!.old_path }),
  );
  const parent = detail.data?.parents[0];
  const changed =
    file &&
    diff.data &&
    changedFile(
      file,
      parent ? { place: 'commit', commit: parent } : null,
      { place: 'commit', commit: id },
      diff.data.version,
    );
  const [subject = '', ...rest] = (detail.data?.message ?? '').split('\n');
  return { detail, file, changed, setPath, diff, subject, body: rest.join('\n').trim() };
}
