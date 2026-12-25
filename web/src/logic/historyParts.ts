import { useCallback, useState } from 'react';
import { api } from '../api/client';
import type { CommitCount, Contributors, Project, Status } from '../api/types';
import { useChanged } from '../lib/changed';
import { sameContent, useResource } from '../lib/useResource';

export type HistoryPart = 'commits' | 'people';

/** The two parts of the history, and how much each of them can show. */
export function useHistoryParts(project: Project, status: Status) {
  const [part, setPart] = useState<HistoryPart>('commits');
  /** The list shows all branches, and not only the current one. */
  const [all, setAll] = useState(true);
  const base = `/projects/${project.id}`;
  const count = useResource(
    `count:${project.id}:${all}:${status.head}`,
    () => api.get<CommitCount>(`${base}/commit-count`, { all }),
    0,
    sameContent,
  );
  const people = useResource(
    `people:${project.id}:${status.head}`,
    () => api.get<Contributors>(`${base}/contributors`),
    0,
    sameContent,
  );
  const { reload: countCommits } = count;
  const { reload: countPeople } = people;
  useChanged(
    project.id,
    useCallback(() => {
      // Returns nothing to wait for: an operation is done before everything is counted.
      void countCommits();
      void countPeople();
    }, [countCommits, countPeople]),
  );

  // What is not known gets no number. An old one next to an error would be a guess.
  const counted = count.error ? undefined : count.data;
  const known = people.error ? undefined : people.data;
  return {
    part,
    setPart,
    all,
    setAll,
    people,
    shallow: counted?.shallow ?? false,
    commitCount: counted?.commits,
    // Only the other answer says whether there may be more people.
    peopleCount: counted && known && known.people.length + known.others,
  };
}

export type HistoryParts = ReturnType<typeof useHistoryParts>;
