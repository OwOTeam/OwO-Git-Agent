import { useEffect, useRef } from 'react';
import { api } from '../api/client';
import type { FileFacts, Project } from '../api/types';
import { useResource } from '../lib/useResource';
import { archivePassword, type Place } from './content';

/** Its size at once, and its MD5 as soon as the whole file was read. */
export function useFileFacts(project: Project, place: Place, version: string) {
  const key = JSON.stringify([project.id, place, version]);
  const running = useRef<AbortController | null>(null);
  // Nobody needs the sum of a file that is no longer shown.
  useEffect(() => () => running.current?.abort(), [key]);
  const load = (md5: boolean, signal?: AbortSignal) => {
    const headers = archivePassword.header(project, place);
    return api.get<FileFacts>(`/projects/${project.id}/facts`, { ...place, md5 }, headers, signal);
  };
  const quick = useResource(key, () => load(false));
  const whole = useResource(key, () => {
    running.current = new AbortController();
    return load(true, running.current.signal);
  });
  return {
    size: (whole.data ?? quick.data)?.size,
    md5: whole.data?.md5,
    failed: whole.error,
  };
}
