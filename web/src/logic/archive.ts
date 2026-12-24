import { useState } from 'react';
import { api, toApiError } from '../api/client';
import type { ArchiveListing, Project } from '../api/types';
import { useResource } from '../lib/useResource';
import { archivePassword, type ChangedFile, type Place } from './content';

/** One version of an archive. */
export interface ArchiveSide {
  /** Null if not even the names can be read. */
  listing: ArchiveListing | null;
  /** A password would show more. `wrong` if the last one did not fit. */
  asks: 'first' | 'wrong' | null;
}

async function open(project: Project, place: Place, wrong = false): Promise<ArchiveSide> {
  const { entry: _, ...query } = place;
  try {
    const listing = await api.get<ArchiveListing>(
      `/projects/${project.id}/archive`,
      query,
      archivePassword.header(project, place),
    );
    return { listing, asks: listing.locked ? (wrong ? 'wrong' : 'first') : null };
  } catch (reason) {
    const { code } = toApiError(reason);
    if (code === 'archive_password_wrong') {
      archivePassword.forget(project, place);
      // The names may be there without one.
      return open(project, place, true);
    }
    if (code === 'archive_password_needed') return { listing: null, asks: wrong ? 'wrong' : 'first' };
    throw reason;
  }
}

/** The files in both versions of an archive, and the way to unlock them. */
export function useArchive(project: Project, file: ChangedFile) {
  const [attempt, setAttempt] = useState(0);
  const key = JSON.stringify([project.id, file, attempt]);
  const sides = useResource(key, async () => {
    const [before, after] = await Promise.all(
      [file.before, file.after].map((place) => (place ? open(project, place) : null)),
    );
    return { before: before ?? null, after: after ?? null };
  });
  const { data } = sides;
  const asking = (['before', 'after'] as const).filter((side) => data?.[side]?.asks);
  return {
    sides,
    asking,
    wrong: asking.some((side) => data![side]!.asks === 'wrong'),
    /** Tried for every version that still asks: usually it is the same. */
    unlock: (password: string) => {
      for (const side of asking) archivePassword.set(project, file[side]!, password);
      setAttempt(attempt + 1);
    },
    /** Different whenever a password was tried, so that contents are read again. */
    attempt,
  };
}
