import { Archive, ArchiveRestore, BookOpen, MessageSquare, Trash2 } from 'lucide-react';
import type { MouseEvent } from 'react';
import type { Project, WorkActor } from '../api/types';
import { useI18n } from '../i18n';
import { isHelper } from '../lib/actors';
import type { MenuEntry } from '../lib/menu';
import type { BoardState } from './board';
import { talkName } from './cardWords';
import type { Conversations } from './conversations';
import { useMenu } from './menu';
import { useOpenTalk } from './talk';

/** What can be done with a conversation of the list, by a right click or the button for it. */
export function useTalkMenu(project: Project, state: BoardState, talks: Conversations) {
  const { t } = useI18n();
  const { open: show } = useMenu();
  const talk = useOpenTalk(project);
  const entries = (actor: WorkActor): MenuEntry[] => {
    const { agent, id, title, active_at: at, archived } = actor;
    const isOpen = state.parts.opened?.id === id;
    /** It goes to another list, so its window has done its work. */
    const and = async (action: Promise<boolean>) => {
      if ((await action) && isOpen) state.parts.open(null);
    };
    return [
      ...(isOpen ? [] : [{ label: t('talks.see'), icon: BookOpen, run: () => state.parts.open(actor) }]),
      { label: t('talk.go_on'), icon: MessageSquare, run: () => void talk.open({ agent, talk: id, title, at, quote: '' }) },
      null,
      {
        label: t(archived ? 'chats.unarchive' : 'chats.archive'),
        icon: archived ? ArchiveRestore : Archive,
        run: () => void and(talks.archive.put(actor, !archived)),
      },
      // Whoever wants to delete one from the archive takes it out first.
      ...(archived ? [] : [{ label: t('board.trash_move'), icon: Trash2, run: () => void and(state.trash.bin([id], talkName(actor, t))) }]),
    ];
  };
  return {
    /** Helpers belong to their conversation, and go wherever it goes. */
    has: (actor: WorkActor) => !isHelper(actor),
    show: (event: MouseEvent, actor: WorkActor) => show(event, talkName(actor, t), entries(actor)),
  };
}

export type TalkMenu = ReturnType<typeof useTalkMenu>;
