import { Archive, ArchiveRestore, Ellipsis, MessageSquare, Pencil, Trash2 } from 'lucide-react';
import { useState, type MouseEvent } from 'react';
import { CodeText } from '../code';
import type { ChatSummary } from '../../api/types';
import { useI18n } from '../../i18n';
import { contextLine } from '../../lib/chatContext';
import type { MenuEntry } from '../../lib/menu';
import type { Assistant } from '../../logic/assistant';
import { useMenu } from '../../logic/menu';
import { Gliding } from '../../parts/Gliding';
import { useKit } from '../../parts/kit';
import './chats.css';

/** Earlier conversations of one project, to go on with or to tidy up. */
export function ChatList({ assistant }: { assistant: Assistant }) {
  const words = useI18n();
  const { t, ago, dateTime } = words;
  const { Empty, IconButton, Loading, Problem, names } = useKit();
  const { open: openMenu } = useMenu();
  const [archived, setArchived] = useState(false);
  const { chats, current, open, rename, remove } = assistant;
  if (chats.error && !chats.data) return <Problem error={chats.error} onRetry={chats.reload} />;
  if (!chats.data) return <Loading />;
  const shown = chats.data.filter((chat) => chat.archived === archived);
  const put = chats.data.length - chats.data.filter((chat) => !chat.archived).length;
  const entries = (chat: ChatSummary): MenuEntry[] => [
    { label: t('chats.open'), icon: MessageSquare, run: () => void open(chat) },
    { label: t('git.rename'), icon: Pencil, run: () => void rename(chat) },
    {
      label: t(chat.archived ? 'chats.unarchive' : 'chats.archive'),
      icon: chat.archived ? ArchiveRestore : Archive,
      run: () => void assistant.setArchived(chat, !chat.archived),
    },
    null,
    { label: t('chats.delete'), icon: Trash2, danger: true, run: () => void remove(chat) },
  ];
  const show = (event: MouseEvent, chat: ChatSummary) => openMenu(event, chat.title, entries(chat));
  return (
    <div className="chats">
      {(put > 0 || archived) && (
        <label className={names.check}>
          <input type="checkbox" checked={archived} onChange={(event) => setArchived(event.target.checked)} />
          <span>{t('chats.show_archived', { count: put })}</span>
        </label>
      )}
      {shown.length === 0 && <Empty icon={MessageSquare} title={t(archived ? 'chats.none_archived' : 'chats.none')} />}
      <Gliding className="chats__list" aria-label={t('chats.title')} hidden={!shown.length}>
        {shown.map((chat) => (
          <li key={chat.id} onContextMenu={(event) => show(event, chat)}>
            <button type="button" aria-current={chat.id === current?.id || undefined} onClick={() => void open(chat)}>
              <span className="chats__title"><CodeText text={chat.title} inline /></span>
              <span className={names.muted}>
                <time dateTime={chat.updated_at} title={dateTime(chat.updated_at)}>
                  {ago(chat.updated_at)}
                </time>{' '}
                · {t('talk.count', { count: chat.messages })}
                {chat.context && ` · ${contextLine(chat.context.total, assistant.contextLimit.limit, words)}`}
              </span>
            </button>
            <IconButton
              icon={Ellipsis}
              label={t('git.more_of', { name: chat.title })}
              onClick={(event) => show(event, chat)}
            />
          </li>
        ))}
      </Gliding>
      <p className={names.muted}>{t('chats.where')}</p>
    </div>
  );
}
