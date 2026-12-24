import { useEffect, useMemo, useState } from 'react';
import { api, ApiError } from '../api/client';
import type { FileChange, Project } from '../api/types';
import { mimeOf } from '../lib/formats';
import { useResource } from '../lib/useResource';

/** One version of a file. */
export interface Place {
  path: string;
  place: 'folder' | 'staged' | 'commit';
  commit?: string;
  /** Path of a file in it, if it is an archive. */
  entry?: string;
}

/** A changed file with both of its versions, as far as they exist. */
export interface ChangedFile {
  path: string;
  before: Place | null;
  after: Place | null;
  /** Changes whenever one of the two does. */
  version: string;
}

type At = Omit<Place, 'path'>;

export function changedFile(file: FileChange, before: At | null, after: At, version: string): ChangedFile {
  const fresh = file.kind === 'added' || file.kind === 'untracked';
  return {
    path: file.path,
    before: before && !fresh ? { ...before, path: file.old_path ?? file.path } : null,
    after: file.kind === 'deleted' ? null : { ...after, path: file.path },
    version,
  };
}

/** Which version of which archive. */
const placeKey = (project: Project, { path, place, commit }: Place) =>
  JSON.stringify([project.id, path, place, commit]);

/** Only in the memory of this window: never stored, never part of an address. */
const passwords = new Map<string, string>();
export const archivePassword = {
  set: (project: Project, place: Place, password: string) => passwords.set(placeKey(project, place), password),
  forget: (project: Project, place: Place) => passwords.delete(placeKey(project, place)),
  header(project: Project, place: Place): Record<string, string> {
    const password = passwords.get(placeKey(project, place));
    // Headers know only plain letters.
    return password === undefined ? {} : { 'x-archive-password': encodeURIComponent(password) };
  },
};

export async function readFile(project: Project, place: Place): Promise<Blob> {
  const base = `/projects/${project.id}`;
  const bytes = place.entry
    ? await api.bytes(`${base}/archive/file`, { ...place }, archivePassword.header(project, place))
    : await api.bytes(`${base}/content`, { ...place });
  // The service does not say what it is, so that nothing can pretend.
  return new Blob([bytes], { type: mimeOf(place.entry ?? place.path) });
}

const LFS = 'version https://git-lfs.github.com/spec/';

export interface Contents {
  before: Blob | null;
  after: Blob | null;
  /** The file itself is not here, only a note where Git LFS keeps it. */
  elsewhere: boolean;
}

export function useContents(project: Project, file: ChangedFile) {
  const key = JSON.stringify([project.id, file]);
  return useResource<Contents>(key, async () => {
    const [before, after] = await Promise.all(
      [file.before, file.after].map((place) => (place ? readFile(project, place) : null)),
    );
    const starts = await Promise.all([before, after].map((blob) => blob?.slice(0, LFS.length).text()));
    return { before: before ?? null, after: after ?? null, elsewhere: starts.includes(LFS) };
  });
}

/** An address for a blob, given back when it is no longer shown. */
export function useAddress(blob: Blob | null): string | undefined {
  const [address, setAddress] = useState<string>();
  useEffect(() => {
    if (!blob) return setAddress(undefined);
    const made = URL.createObjectURL(blob);
    setAddress(made);
    return () => URL.revokeObjectURL(made);
  }, [blob]);
  return address;
}

/** The size of a picture in points. */
export async function measure(source: Blob | string): Promise<{ width: number; height: number }> {
  const address = typeof source === 'string' ? source : URL.createObjectURL(source);
  try {
    const image = new Image();
    image.src = address;
    await image.decode().catch(() => {
      throw new ApiError('preview_failed');
    });
    // A drawing without a size of its own is shown at a common one.
    return { width: image.naturalWidth || 300, height: image.naturalHeight || 150 };
  } finally {
    if (address !== source) URL.revokeObjectURL(address);
  }
}

/** Loads something from a blob, again only when the blob is another one. */
export function useFrom<T>(blobs: (Blob | null)[], load: () => Promise<T>) {
  const ids = blobs.map(idOf).join();
  // `load` may be a new function each time; the blobs decide.
  const run = useMemo(() => load, [ids]);
  return useResource(ids, run);
}

const ids = new WeakMap<Blob, number>();
let last = 0;
function idOf(blob: Blob | null): number {
  if (!blob) return 0;
  if (!ids.has(blob)) ids.set(blob, ++last);
  return ids.get(blob)!;
}
