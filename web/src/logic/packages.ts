import { useDeferredValue, useMemo, useState } from 'react';
import { api } from '../api/client';
import type { PackagesView } from '../api/packages';
import type { Project } from '../api/types';
import { search } from '../lib/packages';
import { useResource } from '../lib/useResource';

/** The packages a project uses, and the ones somebody looks for. Only reads. */
export function usePackages(project: Project) {
  const read = useResource(`packages:${project.id}`, () => api.get<PackagesView>(`/projects/${project.id}/packages`));
  const [busy, setBusy] = useState(false);
  const [filter, setFilter] = useState('');
  // Typing stays quick, even with thousands of lines.
  const wanted = useDeferredValue(filter.trim());
  const groups = read.data?.groups;
  const hits = useMemo(() => search(groups ?? [], wanted), [groups, wanted]);
  return {
    read,
    hits,
    filter,
    setFilter,
    /** What the hits are for: empty while nobody searches. */
    wanted,
    /** While it is read again. */
    busy,
    again: async () => {
      setBusy(true);
      await read.reload();
      setBusy(false);
    },
  };
}
