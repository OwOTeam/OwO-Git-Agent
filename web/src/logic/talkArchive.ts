import { useState } from 'react';
import { api } from '../api/client';
import type { ArchivedTalk, Project } from '../api/types';
import { useI18n } from '../i18n';
import { sameContent, useResource } from '../lib/useResource';
import { talkName } from './cardWords';
import { useAction, useShell } from './shell';

const FRESH = 30_000;

/**
 * Conversations that are over, but worth keeping: the desktop app of Claude has
 * an archive, and the user can add to it here. Only this program notes that.
 * `follow` reads the list of the others again.
 */
export function useTalkArchive(project: Project, follow: () => Promise<void>) {
  const { t } = useI18n();
  const { notify } = useShell();
  const { busy, run } = useAction();
  // It is closed at first, and nothing is read until somebody looks into it.
  const [isOpen, setOpen] = useState(false);
  const [typed, type] = useState('');
  const url = `/projects/${project.id}/board/archive`;
  const list = useResource(isOpen ? url : null, () => api.get<ArchivedTalk[]>(url), FRESH, sameContent);
  const send = (talk: string, archived: boolean) =>
    run('archive', async () => {
      await api.put(url, { talks: [talk], archived });
      await Promise.all([list.reload(), follow()]);
    });
  const words = typed.normalize('NFKC').toLowerCase().split(/\s+/).filter(Boolean);
  const fits = ({ title, opening }: ArchivedTalk) => {
    const text = `${title}\n${opening}`.normalize('NFKC').toLowerCase();
    return words.every((word) => text.includes(word));
  };
  return {
    list,
    shown: list.data?.filter(fits),
    look: () => setOpen(true),
    typed,
    type,
    busy: busy !== null,
    /** Puts it there or takes it out, with a way back. */
    put: async (talk: { id: string; title: string }, archived: boolean) => {
      if (!(await send(talk.id, archived))) return false;
      notify({
        tone: 'ok',
        title: t(archived ? 'board.archived' : 'talks.archive_taken', { title: talkName(talk, t) }),
        action: { label: t('common.undo'), run: () => void send(talk.id, !archived) },
      });
      return true;
    },
  };
}

export type TalkArchive = ReturnType<typeof useTalkArchive>;
