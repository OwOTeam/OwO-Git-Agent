import { CalendarClock, TriangleAlert } from 'lucide-react';
import { useLayoutEffect, useRef, type CSSProperties, type ReactNode } from 'react';
import { CodeText } from '../code';
import type { Project } from '../../api/types';
import { useI18n } from '../../i18n';
import type { ActorId } from '../../lib/actors';
import { partOf, RANGES, type Range, type Stretch } from '../../lib/timeline';
import type { BoardState } from '../../logic/board';
import { talkName } from '../../logic/cardWords';
import { openingPosition, useTimeline, type TimeLine } from '../../logic/timeline';
import { useKit } from '../../parts/kit';
import './timeline.css';

interface Props {
  project: Project;
  state: BoardState;
  onOpen: (id: ActorId) => void;
}

/** One line for each conversation: when it was at work, when it paused, and when two were in each other's way. */
export default function TalkTimeline({ project, state, onOpen }: Props) {
  const { t, language } = useI18n();
  const { Empty, Loading, Problem, Views, names } = useKit();
  const times = useTimeline(project, state.sources.read);
  const { found, range, axis, width, ticks, lines } = times;
  const area = useRef<HTMLDivElement>(null);
  const scale = useRef<HTMLDivElement>(null);
  const isThere = lines.length > 0;
  useLayoutEffect(() => {
    // Choose a place only when opening. A refresh must not undo the user's scrolling.
    const box = area.current;
    if (!box || !scale.current) return;
    const track = scale.current.clientWidth;
    const room = track - (box.scrollWidth - box.clientWidth);
    const left = range === 'all' ? openingPosition(lines, axis, track, room) : box.scrollWidth;
    box.scrollTo({ left, behavior: 'instant' });
  }, [range, isThere]);

  const day = new Intl.DateTimeFormat(language, { day: 'numeric', month: 'short' });
  const hour = new Intl.DateTimeFormat(language, { hour: '2-digit', minute: '2-digit', hourCycle: 'h23' });
  const left = (at: number): CSSProperties => ({ left: `${partOf(at, axis) * 100}%` });
  return (
    <div className="timeline">
      <Views
        label={t('talks.range')}
        value={range}
        options={RANGES.map((id) => ({ id, label: t(`talks.range_${id}`) }))}
        onChange={(id) => times.show(id as Range)}
      />
      {found.error && !found.data && <Problem error={found.error} onRetry={found.reload} />}
      {!found.error && !found.data && <Loading />}
      {found.data && !isThere && <Empty icon={CalendarClock} title={t('talks.time_none')} />}
      {isThere && (
        <>
          <div className="timeline__area" ref={area} role="region" aria-label={t('talks.way_time')} tabIndex={0}>
            <div className="timeline__sheet" style={{ '--timeline-width': `${Math.round(width)}px` } as CSSProperties}>
              <div className="timeline__ticks" ref={scale} data-today={range === 'today' || undefined} aria-hidden>
                {ticks.map(({ at, isDay }) => (
                  <span key={at} style={left(at)} data-day={isDay || undefined}>
                    {(isDay ? day : hour).format(at)}
                  </span>
                ))}
              </div>
              <ul>
                {lines.map((line) => (
                  <Row key={`${line.row.agent} ${line.row.id}`} line={line} times={times} onOpen={onOpen}>
                    {ticks.map(({ at, isDay }) => (
                      <i key={at} className="timeline__line" style={left(at)} data-day={isDay || undefined} />
                    ))}
                  </Row>
                ))}
              </ul>
            </div>
          </div>
          <p className={names.muted}>{t('talks.time_note')}</p>
        </>
      )}
    </div>
  );
}

interface RowProps {
  line: TimeLine;
  times: ReturnType<typeof useTimeline>;
  onOpen: (id: ActorId) => void;
  children: ReactNode;
}

function Row({ line: { row, busy, clashes, words, label }, times: { axis, when }, onOpen, children }: RowProps) {
  const { t } = useI18n();
  const { names } = useKit();
  const place = ({ from, to }: Stretch): CSSProperties => ({
    left: `${partOf(from, axis) * 100}%`,
    width: `${((to - from) / Math.max(axis.to - axis.from, 1)) * 100}%`,
  });
  const [time, ...inTheWay] = words;
  return (
    <li className="timeline__row" data-going={row.going || undefined}>
      <div className="timeline__who">
        <button type="button" className="actor__name" title={talkName(row, t)} onClick={() => onOpen(row)}>
          <CodeText text={talkName(row, t)} inline />
        </button>
        <span className={names.muted}>{time}</span>
        {inTheWay.map((text) => (
          <span key={text} className="clash-line">
            <TriangleAlert size={14} aria-hidden />
            <span><CodeText text={text} inline /></span>
          </span>
        ))}
      </div>
      <div className="timeline__track" role="img" aria-label={label}>
        {children}
        {busy.map((one) => (
          <span key={one.from} className="timeline__busy" style={place(one)} title={when(one)} />
        ))}
        {clashes.map((one, at) => (
          <span key={`${at} ${one.from}`} className="timeline__busy timeline__busy--clash" style={place(one)} title={when(one)} />
        ))}
      </div>
    </li>
  );
}
