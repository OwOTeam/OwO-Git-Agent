import { useEffect, useMemo, useState } from 'react';
import { api, toApiError } from '../api/client';
import type { CommitDetail, CommitPage, FileDiff, Project, Status } from '../api/types';
import { layoutGraph } from '../lib/graph';
import { useResource } from '../lib/useResource';
import { changedFile } from './content';
import { useAction } from './shell';

/** Commits page by page, with search and the lines of the graph. */
export function useHistory(project: Project, status: Status) {
  const { busy, run } = useAction();
  const [all, setAll] = useState(true);
  const [typed, setTyped] = useState('');
  const [search, setSearch] = useState('');
  const [more, setMore] = useState<CommitPage | null>(null);
  const [selected, select] = useState<string | null>(null);

  useEffect(() => {
    const timer = setTimeout(() => setSearch(typed.trim()), 250);
    return () => clearTimeout(timer);
  }, [typed]);

  const load = (cursor?: string | null) =>
    api.get<CommitPage>(`/projects/${project.id}/commits`, { all, search, cursor });
  // The head is part of the key: a new commit starts the list afresh.
  const key = `${project.id}:${all}:${search}:${status.head}`;
  const first = useResource(key, () => load());
  useEffect(() => setMore(null), [key]);

  const commits = useMemo(() => [...(first.data?.commits ?? []), ...(more?.commits ?? [])], [first.data, more]);
  // A search leaves out parents, so lines between its hits would be wrong.
  const graph = useMemo(() => (search ? null : layoutGraph(commits)), [commits, search]);
  const cursor = more ? more.next_cursor : first.data?.next_cursor;
  const loadMore = () =>
    run('more', async () => {
      try {
        const page = await load(cursor);
        setMore({ ...page, commits: [...(more?.commits ?? []), ...page.commits] });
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
    current: selected && commits.some((commit) => commit.id === selected) ? selected : commits[0]?.id,
    select,
  };
}

/** One commit with the difference of the selected file. */
export function useCommitDetail(project: Project, id: string) {
  const [path, setPath] = useState<string | null>(null);
  const base = `/projects/${project.id}/commits/${id}`;
  const detail = useResource(`${project.id}:${id}`, () => api.get<CommitDetail>(base));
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
