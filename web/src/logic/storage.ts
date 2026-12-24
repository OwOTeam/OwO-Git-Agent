import { useRef, useState } from 'react';
import { api } from '../api/client';
import type { Project, Storage, StorageLevel } from '../api/types';
import { useResource } from '../lib/useResource';

/** What a project takes up on the disk, and the folder that is looked into. */
export function useStorage(project: Project) {
  const [path, open] = useState('');
  const counted = useResource(`storage:${project.id}`, () => api.get<Storage>(`/projects/${project.id}/storage`));
  const [counting, setCounting] = useState(false);
  const { data } = counted;
  const inner = useResource(data && path ? `storage:${project.id}:${data.counted_at}:${path}` : null, () =>
    api.get<StorageLevel>(`/projects/${project.id}/storage/folder`, { path }),
  );
  // The last folder stays until the next one is there, so nothing flickers.
  const shown = useRef<StorageLevel | undefined>(undefined);
  shown.current = path ? (inner.data ?? shown.current) : data?.top;
  return {
    counted,
    level: shown.current,
    error: inner.error,
    open,
    /** While it is counted again. */
    counting,
    countAgain: async () => {
      setCounting(true);
      // The folder may be gone afterwards.
      open('');
      await counted.reload();
      setCounting(false);
    },
  };
}
