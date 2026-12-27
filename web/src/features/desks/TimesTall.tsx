import { useState, type CSSProperties } from 'react';
import { CodeText } from '../code';
import { useI18n } from '../../i18n';
import { tracksOf } from '../../lib/deskTimes';
import { eventKey, type DesksState } from '../../logic/desks';
import type { DeskWords } from '../../logic/deskWords';
import { useKit } from '../../parts/kit';
import { EVENT_ICONS } from './events';
import type { TimeDesk } from './Times';

const LANE = 12;
/** So many events are shown at first. A long day has hundreds. */
const FIRST = 20;

/** Where there is no width for the times: one event below the other, the latest on top. */
export function TimesTall({ rows, state, words }: { rows: TimeDesk[]; state: DesksState; words: DeskWords }) {
  const { t } = useI18n();
  const { Button } = useKit();
  const [count, setCount] = useState(FIRST);
  const ids = rows.map(({ desk }) => desk.id);
  const isShown = (id: string | null) => id !== null && ids.includes(id);
  const all = (state.view?.events ?? []).filter(({ from, to }) => isShown(from) || isShown(to)).reverse();
  const events = all.slice(0, count);
  const desks = rows.map(({ desk }) => desk);
  return (
    <>
      <ol className="desk-tall" style={{ '--desk-lanes': `${rows.length * LANE}px` } as CSSProperties}>
        {events.map((event) => {
          const Icon = EVENT_ICONS[event.kind];
          const about = event.from === desks[0]?.id && event.to ? event.to : event.from;
          const column = Math.max(0, ids.indexOf(about));
          const tracks = tracksOf(desks, event);
          return (
            <li key={eventKey(event)} data-later={event.at > state.at || undefined}>
              <span className="desk-tall__lanes" aria-hidden>
                {tracks.map(({ above, below, bend }, at) => (
                  <span key={ids[at]} data-above={above || undefined} data-below={below || undefined} data-bend={bend ?? undefined} style={{ '--desk-tint': rows[at]!.tint, left: at * LANE } as CSSProperties} />
                ))}
                {tracks[column]!.bend && <i style={{ '--desk-tint': rows[column]!.tint, width: column * LANE } as CSSProperties} />}
                <Icon size={12} style={{ '--desk-tint': rows[column]!.tint, left: column * LANE - 4 } as CSSProperties} />
              </span>
              <button type="button" onClick={() => state.replay.seek(event.at)}>
                <time>{words.time(event.at)}</time>
                <span>
                  <b><CodeText text={words.nameOf(about)} inline /></b>
                  <span><CodeText text={words.event(event)} inline /></span>
                </span>
              </button>
            </li>
          );
        })}
      </ol>
      {all.length > count && (
        <Button kind="quiet" onClick={() => setCount(count + FIRST)}>
          {t('desks.earlier', { count: all.length - count })}
        </Button>
      )}
    </>
  );
}
