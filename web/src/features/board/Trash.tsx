import { ArrowRight, MessageSquare, Trash2 } from 'lucide-react';
import { useState } from 'react';
import type { Trashed } from '../../api/types';
import { useI18n } from '../../i18n';
import { AGENTS } from '../../logic/agents';
import type { BoardState } from '../../logic/board';
import { trashedName } from '../../logic/boardTrash';
import { useKit } from '../../parts/kit';
import './board.css';

/** The way to the trash. Without anything in it, there is nothing to say. */
export function TrashButton({ state }: { state: BoardState }) {
  const { t } = useI18n();
  const { Button } = useKit();
  const { all, items, open } = state.trash;
  return (
    <>
      {all.length > 0 && (
        <Button kind="quiet" icon={Trash2} onClick={() => open('all')}>
          {`${t('board.trash')} ${all.length}`}
        </Button>
      )}
      {items && <TrashWindow state={state} items={items} />}
    </>
  );
}

function TrashWindow({ state, items }: { state: BoardState; items: Trashed[] }) {
  const { t, ago } = useI18n();
  const { Button, Empty, Window, names } = useKit();
  const { trash } = state;
  const [marked, mark] = useState<string[]>([]);
  // What was put back or deleted is no longer in the list.
  const chosen = marked.filter((talk) => items.some((item) => item.talk === talk));
  const isBusy = state.busy !== null;
  const toggle = (talk: string, on: boolean) => mark(on ? [...chosen, talk] : chosen.filter((other) => other !== talk));
  return (
    <Window
      title={t('board.trash')}
      wide
      onClose={trash.close}
      footer={
        items.length > 0 && (
          <>
            <Button disabled={!chosen.length || isBusy} onClick={() => void trash.putBack(chosen)}>
              {t('board.trash_back')}
            </Button>
            <Button
              kind="remove"
              icon={Trash2}
              busy={state.busy === 'trash'}
              disabled={!chosen.length || isBusy}
              onClick={() => void trash.remove(chosen)}
            >
              {t('board.trash_delete')}
            </Button>
          </>
        )
      }
    >
      <p>{t('board.trash_text')}</p>
      {items.length === 0 ? (
        <Empty icon={Trash2} title={t('board.trash_empty')} />
      ) : (
        <>
          <label className={names.check}>
            <input
              type="checkbox"
              checked={chosen.length === items.length}
              ref={(field) => {
                if (field) field.indeterminate = chosen.length > 0 && chosen.length < items.length;
              }}
              onChange={(event) => mark(event.target.checked ? items.map((item) => item.talk) : [])}
            />
            {t('board.trash_all', { count: items.length })}
          </label>
          <ul className="trash" aria-label={t('board.trash')}>
            {items.map((item) => (
              <li key={item.talk}>
                <label className={names.check}>
                  <input
                    type="checkbox"
                    checked={chosen.includes(item.talk)}
                    onChange={(event) => toggle(item.talk, event.target.checked)}
                  />
                  <span className="trash__text">
                    <strong>{trashedName(item)}</strong>
                    {item.title && item.opening !== item.title && <span>{item.opening}</span>}
                    <span className={names.muted}>{trash.cause(item)}</span>
                    <span className={names.muted}>{[AGENTS[item.agent], ago(item.at), trash.sizes(item)].join(' · ')}</span>
                  </span>
                </label>
                <span className={names.row}>
                  <Newer item={item} state={state} />
                  {item.cause !== 'command' && (
                    <Button
                      kind="quiet"
                      icon={MessageSquare}
                      label={t('board.trash_read', { title: trashedName(item) })}
                      onClick={() => trash.read(item)}
                    >
                      {t('talk.read')}
                    </Button>
                  )}
                </span>
              </li>
            ))}
          </ul>
        </>
      )}
    </Window>
  );
}

/** Sent again in other words: the way to the conversation that took its place. */
function Newer({ item, state }: { item: Trashed; state: BoardState }) {
  const { t } = useI18n();
  const { Button } = useKit();
  const { newerOf, readNewer } = state.trash;
  const newer = item.cause === 'resent' ? newerOf(item) : undefined;
  if (!newer) return null;
  return (
    <Button kind="quiet" icon={ArrowRight} label={t('board.trash_newer_of', { title: trashedName(item) })} onClick={() => readNewer(newer)}>
      {t('board.trash_newer')}
    </Button>
  );
}

/** The search found something that has no card. */
export function FoundInTrash({ state }: { state: BoardState }) {
  const { t } = useI18n();
  const { Button } = useKit();
  const { found, open } = state.trash;
  if (!found.length) return null;
  return (
    <div>
      <Button kind="quiet" icon={Trash2} onClick={() => open('found')}>
        {t('board.trash_found', { count: found.length })}
      </Button>
    </div>
  );
}
