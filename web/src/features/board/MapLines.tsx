import { Link2, TriangleAlert } from 'lucide-react';
import { useLayoutEffect, useMemo, useRef, useState } from 'react';
import { routes, type Box, type Manner } from '../../lib/routes';
import './map.css';

export interface MapLine {
  /** The boxes at its ends, by their `data-box`. */
  between: [string, string];
  /** `known` is written in a record, and `inferred` was worked out. */
  kind: 'known' | 'inferred' | 'clash';
  /** What its button says and does. Without it, both ends say everything. */
  why?: { label: string; onOpen: () => void };
}

interface Props {
  scale: number;
  manner: Manner;
  lines: MapLine[];
}

/** The boxes as the browser has placed them, measured on the sheet at its full size. */
function measure(sheet: HTMLElement, scale: number): Record<string, Box> {
  const start = sheet.getBoundingClientRect();
  const place = (value: number) => Math.round((value / scale) * 10) / 10;
  const boxes = [...sheet.querySelectorAll<HTMLElement>('[data-box]')].map((element) => {
    const { left, top, width, height } = element.getBoundingClientRect();
    return [element.dataset.box!, { x: place(left - start.left), y: place(top - start.top), width: place(width), height: place(height) }];
  });
  return Object.fromEntries(boxes) as Record<string, Box>;
}

/**
 * Lines across a map that the browser has placed. Those that need an
 * explanation have a button, so that a keyboard and a screen reader get there.
 */
export function MapLines({ scale, manner, lines }: Props) {
  const drawing = useRef<SVGSVGElement>(null);
  const [boxes, setBoxes] = useState<Record<string, Box>>({});
  useLayoutEffect(() => {
    // The boxes stand on the sheet around the drawing. React knows it only after its parts.
    const element = drawing.current!.parentElement!;
    const look = () => {
      const next = measure(element, scale);
      setBoxes((last) => (JSON.stringify(last) === JSON.stringify(next) ? last : next));
    };
    look();
    // Words can wrap later, for example when their font has arrived.
    const watch = new ResizeObserver(look);
    watch.observe(element);
    return () => watch.disconnect();
    // Every time, because anything can have moved.
  });
  const drawn = useMemo(() => {
    const there = lines.flatMap((line) => {
      const [a, b] = line.between.map((end) => boxes[end]);
      return a && b ? [{ line, way: { ends: [a, b] as [Box, Box], button: Boolean(line.why) } }] : [];
    });
    const paths = routes(there.map(({ way }) => way), Object.values(boxes), manner);
    return there.map(({ line }, at) => ({ ...line, ...paths[at]! }));
  }, [boxes, lines, manner]);
  const explained = drawn.flatMap(({ why, ...line }) => (why ? [{ ...line, ...why }] : []));
  return (
    <>
      <svg className="map-lines" aria-hidden ref={drawing}>
        <marker id="map-arrow" viewBox="0 0 8 8" refX="4" refY="4" markerWidth="12" markerHeight="12" markerUnits="userSpaceOnUse" orient="auto">
          <path d="M 0 0 L 8 4 L 0 8 z" />
        </marker>
        {drawn.map(({ between, kind, line, why }) => (
          <g key={`${kind} ${between.join()}`} data-line={kind}>
            {/* Who comes from whom. Between columns, that is clear from the places. */}
            <path className="map-line" d={line} markerMid={manner === 'free' && kind === 'known' ? 'url(#map-arrow)' : undefined} />
            {why && <path className="map-lines__area" d={line} onClick={why.onOpen} />}
          </g>
        ))}
      </svg>
      {explained.length > 0 && (
        <ul className="map-ties">
          {explained.map(({ between, at, kind, label, onOpen }) => (
            <li key={between.join()} style={{ left: at.x, top: at.y }}>
              <button type="button" aria-label={label} title={label} data-line={kind} onClick={onOpen}>
                {kind === 'clash' ? <TriangleAlert size={14} aria-hidden /> : <Link2 size={14} aria-hidden />}
              </button>
            </li>
          ))}
        </ul>
      )}
    </>
  );
}
