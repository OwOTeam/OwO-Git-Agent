import { useState, type KeyboardEvent } from 'react';
import { useI18n } from '../../i18n';
import { roundUp } from '../../lib/contributions';

interface Bar {
  /** First and last day, such as `2026-12-21`. */
  from: string;
  to: string;
  value: number;
}

interface Props {
  bars: Bar[];
  /** The highest bar of all charts next to each other, so they can be compared. */
  highest: number;
  label: string;
  /** The value of a bar in words. */
  tell: (value: number) => string;
  /** Numbers next to the chart. */
  scale?: (value: number) => string;
  /** With a scale, dates and the arrow keys. */
  large?: boolean;
}

/** The first, the middle and the last day, each only once. */
function days(bars: Bar[]) {
  const [first, last] = [bars[0]!.from, bars.at(-1)!.to];
  if (first === last) return [first];
  return [first, bars.length > 2 ? bars[Math.round((bars.length - 1) / 2)]!.from : '', last];
}

/** How much was done, over time. One colour, because it is one thing. */
export function Bars({ bars, highest, label, tell, scale, large }: Props) {
  const { number, day } = useI18n();
  const mark = scale ?? number;
  const [at, setAt] = useState<number | null>(null);
  const top = roundUp(highest);
  const bar = at === null ? undefined : bars[at];
  const onKeys = (event: KeyboardEvent) => {
    const next = { ArrowRight: (at ?? -1) + 1, ArrowLeft: (at ?? bars.length) - 1, Home: 0, End: bars.length - 1 }[
      event.key
    ];
    if (event.key === 'Escape') setAt(null);
    if (next === undefined) return;
    event.preventDefault();
    setAt(Math.max(0, Math.min(next, bars.length - 1)));
  };
  return (
    <figure className={`bars ${large ? 'bars--large' : ''}`} onPointerLeave={() => setAt(null)}>
      {large && (
        <div className="bars__scale" aria-hidden>
          <span>{mark(top)}</span>
          <span>{top > 1 && mark(top / 2)}</span>
          <span>{mark(0)}</span>
        </div>
      )}
      <div
        className="bars__plot"
        role={large ? 'application' : 'img'}
        aria-label={label}
        tabIndex={large ? 0 : undefined}
        onKeyDown={large ? onKeys : undefined}
        onBlur={() => setAt(null)}
      >
        {bars.map((item, index) => (
          // The whole height reacts, so that low bars can be pointed at too.
          <span
            key={item.from}
            className="bars__slot"
            data-on={index === at || undefined}
            onPointerEnter={() => setAt(index)}
          >
            {item.value > 0 && <span style={{ height: `${(item.value / top) * 100}%` }} />}
          </span>
        ))}
        {bar && (
          <span
            className="bars__tip"
            data-side={at! > bars.length / 2 ? 'left' : 'right'}
            style={{ left: `${((at! + 0.5) / bars.length) * 100}%` }}
            role="status"
          >
            <strong>{tell(bar.value)}</strong>
            <span>
              {day(bar.from)}
              {bar.to !== bar.from && ` – ${day(bar.to)}`}
            </span>
          </span>
        )}
      </div>
      {large && (
        <div className="bars__days" aria-hidden>
          {days(bars).map((date, index) => (
            <span key={index}>{date && day(date)}</span>
          ))}
        </div>
      )}
    </figure>
  );
}
