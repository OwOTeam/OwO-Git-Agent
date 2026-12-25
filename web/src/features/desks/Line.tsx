import { GitMerge } from 'lucide-react';
import type { Desk } from '../../api/desks';
import { useI18n } from '../../i18n';
import type { DesksState } from '../../logic/desks';
import type { DeskWords } from '../../logic/deskWords';
import { QueueMark } from '../queue/QueueMark';
import { ItemMark } from './Marks';

/** Whose heavy work runs or waits for its turn, and how much has been merged. */
export function Line({ desks, state, words }: { desks: Desk[]; state: DesksState; words: DeskWords }) {
  const { t } = useI18n();
  const inLine = desks.flatMap((desk) =>
    state.look(desk).items.flatMap(({ item, state: its }) => (item.line && (its === 'running' || its === 'waiting') ? [{ desk, item, its, since: item.line[0] }] : [])),
  );
  inLine.sort((a, b) => a.its.localeCompare(b.its) || a.since - b.since);
  const merged = state.events.filter(({ kind }) => kind === 'merged').length;
  return (
    <section className="desk-line" aria-label={t('queue.title')}>
      <h3>{t('queue.title')}</h3>
      {inLine.length ? (
        <ol>
          {inLine.map(({ desk, item, its }) => (
            <li key={`${desk.id} ${item.id}`}>
              <ItemMark state={its} />
              <span>{t(`desks.line_${its}`, { name: words.name(desk) })}</span>
            </li>
          ))}
        </ol>
      ) : (
        <p>{t('desks.line_empty')}</p>
      )}
      {/* The line of the whole computer. Nobody writes down how it was before. */}
      {state.replay.at === null && <QueueMark />}
      {merged > 0 && (
        <p className="desk-line__merged">
          <GitMerge size={14} aria-hidden />
          <span>{t('desks.merged', { count: merged })}</span>
        </p>
      )}
    </section>
  );
}
