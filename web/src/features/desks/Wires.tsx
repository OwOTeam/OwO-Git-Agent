import { useLayoutEffect, useMemo, useRef, useState, type CSSProperties } from 'react';
import type { DeskEvent } from '../../api/desks';
import { underWay } from '../../lib/desks';
import type { Box } from '../../lib/routes';
import { wire } from '../../lib/wires';
import { eventKey, FLIGHT } from '../../logic/desks';
import { EVENT_ICONS } from './events';

interface Props {
  lead: string;
  /** Those who are connected with the lead. */
  team: string[];
  events: DeskEvent[];
  /** Came in just now. */
  arrivals: DeskEvent[];
  /** The moment that is shown, and how fast it goes on. `null` for now. */
  replay: { at: number; pace: number } | null;
}

interface Places {
  boxes: Record<string, Box>;
  width: number;
  gap: number;
}

function measure(floor: HTMLElement): Places {
  const start = floor.getBoundingClientRect();
  const boxes = [...floor.querySelectorAll<HTMLElement>('[data-desk]')].map((element) => {
    const { left, top, width, height } = element.getBoundingClientRect();
    return [element.dataset.desk!, { x: Math.round(left - start.left), y: Math.round(top - start.top), width: Math.round(width), height: Math.round(height) }];
  });
  return { boxes: Object.fromEntries(boxes) as Record<string, Box>, width: start.width, gap: parseFloat(getComputedStyle(floor).columnGap) || 0 };
}

/**
 * The lines from the one that leads to the others, and what is on its way
 * along them. Everything in here is said in words elsewhere, too.
 */
export function Wires({ lead, team, events, arrivals, replay }: Props) {
  const drawing = useRef<SVGSVGElement>(null);
  const [places, setPlaces] = useState<Places | null>(null);
  useLayoutEffect(() => {
    const floor = drawing.current!.parentElement!;
    const look = () => {
      const next = measure(floor);
      setPlaces((last) => (JSON.stringify(last) === JSON.stringify(next) ? last : next));
    };
    look();
    const watch = new ResizeObserver(look);
    watch.observe(floor);
    return () => watch.disconnect();
    // Every time, because a desk can have become higher.
  });
  const lines = useMemo(() => {
    const from = places?.boxes[lead];
    if (!from) return new Map<string, string>();
    return new Map(team.flatMap((id) => (places.boxes[id] ? [[id, wire(from, places.boxes[id], places.gap, places.width)] as const] : [])));
  }, [places, lead, team]);

  const flights = replay
    ? underWay(events, replay.at, (replay.pace * FLIGHT) / 1000)
    : arrivals.map((event) => ({ event, way: null }));
  const flying = flights.flatMap(({ event, way }) => {
    const isOut = event.from === lead;
    const line = lines.get((isOut ? event.to : event.to === lead ? event.from : null) ?? '');
    return line ? [{ event, line, isOut, way }] : [];
  });
  return (
    <>
      <svg className="desk-wires" aria-hidden ref={drawing}>
        {[...lines].map(([id, line]) => (
          <path key={id} d={line} />
        ))}
        {/* Last, so that no quiet line runs across them. */}
        {flying.map(({ event, line }) => (
          <path key={eventKey(event)} d={line} data-live />
        ))}
      </svg>
      {flying.map(({ event, line, isOut, way }) => {
        const Icon = EVENT_ICONS[event.kind];
        const distance = way === null ? undefined : `${(isOut ? way : 1 - way) * 100}%`;
        return (
          <span
            key={eventKey(event)}
            className="desk-flight"
            data-way={way === null ? (isOut ? 'out' : 'back') : undefined}
            aria-hidden
            style={{ offsetPath: `path("${line}")`, offsetDistance: distance } as CSSProperties}
          >
            <Icon size={14} />
          </span>
        );
      })}
    </>
  );
}
