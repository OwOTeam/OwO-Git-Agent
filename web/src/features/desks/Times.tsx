import { memo, useLayoutEffect, useRef, useState, type CSSProperties } from 'react';
import { CodeText } from '../code';
import type { Desk, DeskEvent } from '../../api/desks';
import { partsOf, placeIn, ticksIn } from '../../lib/deskTimes';
import type { Span } from '../../logic/replay';
import type { DesksState } from '../../logic/desks';
import type { DeskWords } from '../../logic/deskWords';
import { DESKS } from '../../parts/results';

export interface TimeDesk {
  desk: Desk;
  tint: string;
  /** Its line begins at the one that leads. */
  isTeam: boolean;
}

/** The height of one line, and of the row with the hours. */
const PITCH = 28;
const HEAD = 26;
const BEND = 8;
/** These states are worth a picture on the line. */
const NAMED = new Set(['in_line', 'your_turn', 'done', 'failed', 'unclear', 'halted']);

/** One line for each desk. It leaves the first one where work was handed out, and comes back where it was merged. */
export function Times({ rows, state, words }: { rows: TimeDesk[]; state: DesksState; words: DeskWords }) {
  const track = useRef<HTMLDivElement>(null);
  const [width, setWidth] = useState(0);
  useLayoutEffect(() => {
    const element = track.current!;
    const watch = new ResizeObserver(() => setWidth(element.clientWidth));
    watch.observe(element);
    return () => watch.disconnect();
  }, []);
  const { range, at } = state;
  const place = placeIn(range, at);
  return (
    <div className="desk-times__area" aria-hidden>
      <ol style={{ paddingTop: HEAD }}>
        {rows.map(({ desk, tint }) => (
          <li key={desk.id} style={{ '--desk-tint': tint, height: PITCH } as CSSProperties}>
            <span><CodeText text={words.name(desk)} inline /></span>
          </li>
        ))}
      </ol>
      <div ref={track} className="desk-times__track" style={{ height: HEAD + rows.length * PITCH }}>
        {width > 0 && <Lanes rows={rows} events={state.view?.events ?? []} range={range} width={width} time={words.time} clock={words.clock} />}
        <span className="desk-times__later" style={{ left: `${place * 100}%` }} />
        <span className="desk-times__head" style={{ '--desk-place': place, left: `${place * 100}%` } as CSSProperties}>
          <output>{words.time(at)}</output>
        </span>
      </div>
    </div>
  );
}

interface LanesProps {
  rows: TimeDesk[];
  events: DeskEvent[];
  range: Span;
  width: number;
  time: (seconds: number) => string;
  clock: (seconds: number) => string;
}

/** The picture does not depend on the moment that is shown, so it is not drawn again while times are played. */
const Lanes = memo(
  function Lanes({ rows, events, range, width, time, clock }: LanesProps) {
    const x = (at: number) => Math.round(placeIn(range, at) * width * 10) / 10;
    const y = (row: number) => HEAD + row * PITCH + PITCH / 2;
    const height = HEAD + rows.length * PITCH;
    const ticks = ticksIn(range, width);
    return (
      <>
        {ticks.map(
          ({ at, place, says }) =>
            says && (
              <small key={at} style={{ left: `${place * 100}%` }} data-edge={place < 0.04 ? 'start' : undefined}>
                {says === 'day' ? time(at) : clock(at)}
              </small>
            ),
        )}
        <svg width={width} height={height} viewBox={`0 0 ${width} ${height}`}>
          {ticks.map(({ at }) => (
            <path key={at} data-of="hour" d={`M${x(at)} ${HEAD - 4}V${height}`} />
          ))}
          {rows.map(({ desk, tint, isTeam }, row) => {
            const parts = partsOf(desk, range);
            const first = parts[0];
            if (!first) return null;
            const line = y(row);
            const hasFork = isTeam && row > 0 && first.from > range.from;
            const merges = events.filter((event) => event.kind === 'merged' && event.from === desk.id && event.at >= range.from);
            return (
              <g key={desk.id} style={{ '--desk-tint': tint } as CSSProperties} data-lead={row === 0 || undefined}>
                {hasFork && <path data-of="fork" d={`M${x(first.from) - BEND} ${y(0)}V${line - BEND}Q${x(first.from) - BEND} ${line} ${x(first.from)} ${line}`} />}
                {merges.map(({ at }) => (
                  <path key={at} data-of="fork" d={`M${x(at) - BEND} ${line}Q${x(at)} ${line} ${x(at)} ${line - BEND}V${y(0)}`} />
                ))}
                {parts.map((part) => (
                  <path key={part.from} data-of="lane" data-state={part.state} d={`M${x(part.from)} ${line}H${Math.max(x(part.from) + 1, x(part.to))}`} />
                ))}
                {merges.map(({ at }) => (
                  <circle key={at} data-of="merge" cx={x(at)} cy={y(0)} r={4.5} />
                ))}
                {parts.map((part) => {
                  if (!NAMED.has(part.state)) return null;
                  const { icon: Icon, tone } = DESKS[part.state];
                  return (
                    <g key={part.from} data-of="stop" data-tone={tone} transform={`translate(${x(part.from)} ${line})`}>
                      <circle r={8} />
                      <Icon x={-6} y={-6} size={12} strokeWidth={2.6} />
                    </g>
                  );
                })}
              </g>
            );
          })}
        </svg>
      </>
    );
  },
  (old, next) =>
    old.width === next.width &&
    old.events === next.events &&
    old.time(0) === next.time(0) &&
    old.rows.length === next.rows.length &&
    old.rows.every(({ desk, tint, isTeam }, at) => desk === next.rows[at]!.desk && tint === next.rows[at]!.tint && isTeam === next.rows[at]!.isTeam) &&
    old.range.from === next.range.from &&
    // The end moves on with the clock. Less than a pixel is nothing to draw.
    (next.range.to - old.range.to) * old.width < old.range.to - old.range.from,
);
