import { Link2, TriangleAlert } from 'lucide-react';
import { useLayoutEffect, useMemo, useState, type RefObject } from 'react';
import { routes, type Box } from '../../lib/routes';
import './map.css';

export interface MapLine {
  /** The boxes at its ends, by their `data-box`. */
  between: [string, string];
  clash: boolean;
  label: string;
  onOpen: () => void;
}

interface Props {
  /** The boxes stand on it, and the lines lie between them. */
  sheet: RefObject<HTMLElement | null>;
  scale: number;
  /** The room between two columns. */
  gap: number;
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
 * Lines across a map that the browser has placed. Each has a button in its
 * middle, so that a keyboard and a screen reader get there, too.
 */
export function MapLines({ sheet, scale, gap, lines }: Props) {
  const [boxes, setBoxes] = useState<Record<string, Box>>({});
  useLayoutEffect(() => {
    const element = sheet.current!;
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
      return a && b ? [{ line, ends: [a, b] as [Box, Box] }] : [];
    });
    const paths = routes(there.map(({ ends }) => ends), gap);
    return there.map(({ line }, at) => ({ ...line, ...paths[at]! }));
  }, [boxes, gap, lines]);
  if (!drawn.length) return null;
  return (
    <>
      <svg className="map-lines" aria-hidden>
        {drawn.map(({ between, line, clash, onOpen }) => (
          <g key={between.join()} data-clash={clash || undefined}>
            <path d={line} />
            <path className="map-lines__area" d={line} onClick={onOpen} />
          </g>
        ))}
      </svg>
      <ul className="map-ties">
        {drawn.map(({ between, at, clash, label, onOpen }) => (
          <li key={between.join()} style={{ left: at.x, top: at.y }}>
            <button type="button" aria-label={label} title={label} data-clash={clash || undefined} onClick={onOpen}>
              {clash ? <TriangleAlert size={14} aria-hidden /> : <Link2 size={14} aria-hidden />}
            </button>
          </li>
        ))}
      </ul>
    </>
  );
}
