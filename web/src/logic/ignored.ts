import { useEffect, useState } from 'react';
import { api } from '../api/client';
import type { Ignored } from '../api/ignore';
import type { Project } from '../api/types';
import { useChanged } from '../lib/changed';
import { sameContent, useResource } from '../lib/useResource';

const SHOWN_KEY = 'owo-ignored:';
const NONE: string[] = [];

/**
 * Ignored files for the tree, if they are wanted. What is in an ignored folder
 * is only read once it is open, because there can be tens of thousands.
 */
export function useIgnoredFiles(project: Project, open: ReadonlySet<string>) {
  const key = SHOWN_KEY + project.id;
  const [shown, setShown] = useState(localStorage.getItem(key) === 'yes');
  const read = async () => {
    const get = (folder: string) => api.get<Ignored>(`/projects/${project.id}/ignore/files`, folder ? { folder } : {});
    const top = await get('');
    const paths = [...top.paths];
    let more = top.more;
    // Folders in the list grow it, so the ones below are reached as well.
    for (let at = 0; at < paths.length; at += 1) {
      const folder = paths[at]!.slice(0, -1);
      if (!paths[at]!.endsWith('/') || !open.has(folder)) continue;
      // It can be gone by now.
      const inside = await get(folder).catch(() => null);
      paths.push(...(inside?.paths ?? []));
      more ||= inside?.more ?? false;
    }
    return { paths, more };
  };
  const wanted = [...open].sort().join('\n');
  const files = useResource(shown ? `ignored:${project.id}` : null, read, 15_000, sameContent);
  const { reload } = files;
  useChanged(project.id, reload);
  // Another folder was opened.
  useEffect(() => {
    void reload();
  }, [wanted, reload]);
  return {
    shown,
    paths: (shown && files.data?.paths) || NONE,
    more: shown && (files.data?.more ?? false),
    error: shown ? files.error : undefined,
    reload,
    toggle: () => {
      localStorage.setItem(key, shown ? 'no' : 'yes');
      setShown(!shown);
    },
  };
}
