import { ArrowRight, Undo2, MessageSquare, Trash2 } from 'lucide-react';
import { useId, useState } from 'react';
import type { Trashed } from '../../api/types';
import { useI18n } from '../../i18n';
import { AGENTS } from '../../logic/agents';
import type { BoardState } from '../../logic/board';
import { trashedName, trashGroups } from '../../logic/boardTrash';
import { Gliding } from '../../parts/Gliding';
import { useKit } from '../../parts/kit';
import './board.css';

/** The way to the trash. Also when there is nothing in it yet. */
export function TrashButton({ state }: { state: BoardState }) {
  const { t } = useI18n();
  const { Button } = useKit();
  const { all, items, open } = state.trash;
  return (
    <>
      <Button kind="quiet" icon={Trash2} onClick={() => open('all')}>
        {`${t('board.trash')} ${all.length}`}
      </Button>
      {items && <TrashWindow state={state} items={items} />}
    </>
  );
}

function TrashWindow({ state, items }: { state: BoardState; items: Trashed[] }) {
  const { t } = useI18n();
  const { Button, Empty, Window } = useKit();
  const { trash } = state;
  const [marked, mark] = useState<string[]>([]);
  // What was put back or deleted is no longer in the list.
  const chosen = marked.filter((talk) => items.some((item) => item.talk === talk));
  const isBusy = state.busy !== null;
  /** Of one group, without touching the other. */
  const pick = (talks: string[], on: boolean) => mark([...chosen.filter((talk) => !talks.includes(talk)), ...(on ? talks : [])]);
  return (
    <Window
      title={t('board.trash')}
      wide
      onClose={trash.close}
      footer={
        items.length > 0 && (
          <>
            <Button icon={Undo2} disabled={!chosen.length || isBusy} onClick={() => void trash.putBack(chosen)}>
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
      {items.length > 0 && <p>{t('board.trash_text')}</p>}
      {items.length === 0 ? (
        <Empty icon={Trash2} title={t('board.trash_empty')}>
          <p>{t('board.trash_scope')}</p>
        </Empty>
      ) : (
        <div className="trash-groups">
          {trashGroups(items).map((group) => (
            <TrashGroup key={group.by} {...group} chosen={chosen} onPick={pick} state={state} />
          ))}
        </div>
      )}
    </Window>
  );
}

interface GroupProps {
  by: 'user' | 'rules';
  items: Trashed[];
  chosen: string[];
  onPick: (talks: string[], on: boolean) => void;
  state: BoardState;
}

/** What the user put there and what the rules did stand apart, so that nobody deletes one with the other by accident. */
function TrashGroup({ by, items, chosen, onPick, state }: GroupProps) {
  const { t, ago } = useI18n();
  const { Button, names } = useKit();
  const { trash } = state;
  const id = useId();
  const talks = items.map((item) => item.talk);
  const picked = talks.filter((talk) => chosen.includes(talk)).length;
  return (
    <section className="trash-group" aria-labelledby={id}>
      <h3 id={id}>
        {t(`board.trash_by_${by}`)} <span className={names.muted}>{items.length}</span>
      </h3>
      <p className={names.muted}>{t(`board.trash_by_${by}_text`)}</p>
      <label className={names.check}>
        <input
          type="checkbox"
          checked={picked === items.length}
          ref={(field) => {
            if (field) field.indeterminate = picked > 0 && picked < items.length;
          }}
          onChange={(event) => onPick(talks, event.target.checked)}
        />
        {t('board.trash_all', { count: items.length })}
      </label>
      <Gliding className="trash" aria-labelledby={id}>
        {items.map((item) => (
          <li key={item.talk}>
            <label className={names.check}>
              <input type="checkbox" checked={chosen.includes(item.talk)} onChange={(event) => onPick([item.talk], event.target.checked)} />
              <span className="trash__text">
                <strong>{trashedName(item)}</strong>
                {item.title && item.opening !== item.title && <span>{item.opening}</span>}
                {by === 'rules' && <span className={names.muted}>{trash.cause(item)}</span>}
                <span className={names.muted}>{[AGENTS[item.agent], ago(item.at), trash.sizes(item)].join(' · ')}</span>
              </span>
            </label>
            <span className={names.row}>
              <Newer item={item} state={state} />
              {item.cause !== 'command' && (
                <Button kind="quiet" icon={MessageSquare} label={t('board.trash_read', { title: trashedName(item) })} onClick={() => trash.read(item)}>
                  {t('talk.read')}
                </Button>
              )}
            </span>
          </li>
        ))}
      </Gliding>
    </section>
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
