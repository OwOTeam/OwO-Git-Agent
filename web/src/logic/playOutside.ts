import { useState } from 'react';
import { api, toApiError } from '../api/client';
import type { Project } from '../api/types';
import { formatOf } from '../lib/formats';
import { useI18n } from '../i18n';
import type { Place } from './content';
import { useShell } from './shell';

/** Only what lies in the folder as it is: an old version is not a file that a program could open. */
const canPlayOutside = ({ path, place, entry }: Place) =>
  place === 'folder' && entry === undefined && ['audio', 'video'].includes(formatOf(path) ?? '');

/** Opens a sound or film with the player of the system. Null if that is not possible. */
export function usePlayOutside(project: Project, place: Place) {
  const { explain } = useI18n();
  const { notify } = useShell();
  const [busy, setBusy] = useState(false);
  if (!canPlayOutside(place)) return null;
  const play = async () => {
    setBusy(true);
    try {
      await api.post(`/projects/${project.id}/play`, { path: place.path });
    } catch (error) {
      const failure = toApiError(error);
      notify({ tone: 'problem', title: explain(failure), detail: failure.detail });
    } finally {
      setBusy(false);
    }
  };
  return { busy, play };
}
