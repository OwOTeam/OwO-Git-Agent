import { useState, type KeyboardEvent } from 'react';
import { useI18n } from '../../i18n';
import { roundUp, type Bar, type Measure } from '../../lib/contributions';

interface Props {
  bars: Bar[];
  measure: Measure;
  /** The highest bar of all charts next to each other, so they can be compared. */
  highest: number;
  label: string;
  /** With a scale, dates and the arrow keys. */
  large?: boolean;
}

/** How much was done, over time. One colour, because it is one thing. */
export function Bars({ bars, measure, highest, label, large }: Props) {
  const { t, number, day } = useI18n();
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
          <span>{number(top)}</span>
          <span>{top > 1 && number(top / 2)}</span>
          <span>0</span>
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
            {item[measure] > 0 && <span style={{ height: `${(item[measure] / top) * 100}%` }} />}
          </span>
        ))}
        {bar && (
          <span
            className="bars__tip"
            data-side={at! > bars.length / 2 ? 'left' : 'right'}
            style={{ left: `${((at! + 0.5) / bars.length) * 100}%` }}
            role="status"
          >
            <strong>{t(`people.${measure}_count`, { count: bar[measure], number: number(bar[measure]) })}</strong>
            <span>
              {day(bar.from)} – {day(bar.to)}
            </span>
          </span>
        )}
      </div>
      {large && (
        <div className="bars__days" aria-hidden>
          {[0, 0.5, 1].map((part) => (
            <span key={part}>{day(bars[Math.round(part * (bars.length - 1))]![part === 1 ? 'to' : 'from'])}</span>
          ))}
        </div>
      )}
    </figure>
  );
}
