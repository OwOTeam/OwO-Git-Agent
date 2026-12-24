import type { GraphRow } from '../lib/graph';

const STEP = 14;
const HEIGHT = 48;
const COLORS = 6;
const MAX_COLUMNS = 8;

/** 48 units are 3rem, so rows and lines grow together with the text size. */
const rem = (units: number) => `${units / 16}rem`;

/**
 * The lines of the history next to one commit. The first 3rem hold the commit.
 * Where names of branches make a row higher, straight lines fill the rest.
 */
export function Graph({ row }: { row: GraphRow }) {
  const x = (column: number) => Math.min(column, MAX_COLUMNS) * STEP + STEP / 2;
  const middle = HEIGHT / 2;
  const color = (column: number) => `lane lane--${column % COLORS}`;
  const curve = (from: number, y1: number, to: number, y2: number) => {
    const bend = (y1 + y2) / 2;
    return `M${x(from)} ${y1} C${x(from)} ${bend} ${x(to)} ${bend} ${x(to)} ${y2}`;
  };
  const width = Math.min(row.width, MAX_COLUMNS + 1) * STEP;
  const below = [...new Set([...row.passing.map(([, to]) => to), ...row.outgoing])];
  return (
    <span className="graph" aria-hidden>
      <svg viewBox={`0 0 ${width} ${HEIGHT}`} style={{ width: rem(width), height: rem(HEIGHT) }}>
        {row.passing.map(([from, to]) => (
          <path key={`p${from}`} className={color(to)} d={curve(from, 0, to, HEIGHT)} />
        ))}
        {row.incoming.map((from) => (
          <path key={`i${from}`} className={color(from)} d={curve(from, 0, row.column, middle)} />
        ))}
        {row.outgoing.map((to) => (
          <path key={`o${to}`} className={color(to)} d={curve(row.column, middle, to, HEIGHT)} />
        ))}
        <circle className={color(row.column)} cx={x(row.column)} cy={middle} r={4} />
      </svg>
      <svg className="graph__rest" viewBox={`0 0 ${width} 1`} preserveAspectRatio="none" style={{ width: rem(width) }}>
        {below.map((to) => (
          <path key={to} className={color(to)} d={`M${x(to)} 0 V1`} />
        ))}
      </svg>
    </span>
  );
}
