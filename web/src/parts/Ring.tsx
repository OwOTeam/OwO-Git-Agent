import type { Reached } from '../lib/transfers';

const RADIUS = 8;
const ALL = 2 * Math.PI * RADIUS;
/** Between two parts. */
const GAP = 2.4;
const LENGTH = ALL / 4 - GAP;

/** The four steps of a transfer, small enough for a button. */
export function Ring({ done, part, late = false }: Reached) {
  const arc = (at: number, look: string, length: number) => (
    <circle
      key={`${at} ${look}`}
      className={look}
      cx={10}
      cy={10}
      r={RADIUS}
      strokeDasharray={`${length} ${ALL - length}`}
      strokeDashoffset={-((at * ALL) / 4 + GAP / 2)}
    />
  );
  return (
    <svg className="ring" viewBox="0 0 20 20" data-late={late || undefined} aria-hidden="true">
      {[0, 1, 2, 3].map((at) => arc(at, 'ring__track', LENGTH))}
      {[0, 1, 2, 3].filter((at) => at < done).map((at) => arc(at, 'ring__done', LENGTH))}
      {part > 0 && done < 4 && arc(done, 'ring__now', LENGTH * part)}
    </svg>
  );
}
