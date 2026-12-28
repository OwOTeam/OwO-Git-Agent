import { useLayoutEffect, useMemo, useRef, useState, type KeyboardEvent, type PointerEvent } from 'react';
import type { Usage } from '../../api/types';
import { useI18n } from '../../i18n';
import { addDays, calendarDays, dayForKey, monthMarks, type CalendarDay, type Measure } from '../../lib/calendar';
import { costKind } from '../../lib/usage';
import type { UsageSource, UsageState } from '../../logic/usage';
import { useKit } from '../../parts/kit';
import { heatLevel, totalPeriod } from './calendarMarks';

interface Props {
  usage: Pick<Usage, 'from' | 'to' | 'days'>;
  state: UsageState;
  measure: Measure;
  onMeasure?: (measure: Measure) => void;
}

interface Pointed {
  day: string;
  /** Where its description goes, inside the figure. */
  x: number;
  y: number;
  left: boolean;
  above: boolean;
}

/** The unit belongs to the figure, not to the total or its breakdown. */
export function Calendar({ onMeasure, ...props }: Props) {
  const { t } = useI18n();
  const { Card, Views } = useKit();
  const talks = props.state.source === 'talks';
  const choices = talks ? ['tokens', 'cost'] : ['cost', 'tokens'];
  const toggle = onMeasure && (
    <div className="heat__toggle">
      <Views
        label={t('people.measure')}
        value={props.measure}
        options={choices.map((id) => ({ id, label: t(`usage.measure_${id === 'cost' && talks ? 'would' : id}`) }))}
        onChange={(id) => onMeasure(id as Measure)}
      />
    </div>
  );
  return (
    <Card title={`${t('usage.calendar')} · ${t('usage.past_year')}`} mark={toggle}>
      <HeatMap {...props} />
    </Card>
  );
}

/** A year of days, one column for each week. One colour, because it is one thing: the darker, the more. */
function HeatMap({ usage, state, measure }: Props) {
  const { source, day: chosen, choose: onChoose } = state;
  const period = totalPeriod(usage.to, state.period);
  const tokens = measure === 'tokens';
  const unit = tokens ? 'usage.measure_tokens' : source === 'talks' ? 'usage.would_unit' : 'usage.cost_unit';
  const { t, month, weekday } = useI18n();
  const { names } = useKit();
  const figure = useRef<HTMLElement>(null);
  const area = useRef<HTMLDivElement>(null);
  const [pointed, setPointed] = useState<Pointed | null>(null);
  const days = useMemo(() => calendarDays(usage, measure), [usage, measure]);
  const shown = days.find((item) => item.day === pointed?.day);
  const monday = days.find((item) => item.weekday === 0)?.day ?? usage.from;

  // Where a year does not fit, the latest weeks are the ones to see.
  useLayoutEffect(() => {
    area.current!.scrollLeft = area.current!.scrollWidth;
  }, []);

  const point = (cell: HTMLElement) => {
    const box = cell.getBoundingClientRect();
    const all = figure.current!.getBoundingClientRect();
    const x = box.left + box.width / 2 - all.left;
    const { weekday } = days.find((item) => item.day === cell.dataset.day)!;
    // Below the last row, it would stand out of the panel.
    const above = weekday < 4 || weekday === 6;
    const y = (above ? box.top : box.bottom) - all.top;
    setPointed({ day: cell.dataset.day!, x, y, left: x > all.width / 2, above });
  };
  const onKeys = (event: KeyboardEvent) => {
    if (event.key === 'Escape' && pointed) {
      event.stopPropagation();
      event.preventDefault();
      setPointed(null);
      return;
    }
    if ((event.key === 'Enter' || event.key === ' ') && pointed) {
      event.preventDefault();
      onChoose(pointed.day);
      return;
    }
    const next = dayForKey(event.key, pointed?.day ?? chosen, usage.from, usage.to);
    if (!next) return;
    event.preventDefault();
    const cell = area.current!.querySelector<HTMLElement>(`[data-day="${next}"]`)!;
    cell.scrollIntoView({ block: 'nearest', inline: 'nearest' });
    point(cell);
  };
  const cellAt = (event: { target: EventTarget }) => (event.target as Element).closest<HTMLElement>('[data-day]');
  const onPointer = (event: PointerEvent) => {
    const cell = cellAt(event);
    if (cell && cell.dataset.day !== pointed?.day) point(cell);
  };

  return (
    <figure ref={figure} className="heat" onPointerLeave={() => setPointed(null)}>
      <div className="heat__both">
        <div className="heat__weekdays" aria-hidden>
          {[0, 2, 4].map((at) => (
            <span key={at} style={{ gridRow: at + 2 }}>
              {weekday(addDays(monday, at))}
            </span>
          ))}
        </div>
        <div
          ref={area}
          className="heat__area"
          role="application"
          aria-label={t(`usage.calendar_${measure === 'cost' && source === 'talks' ? 'would' : measure}`)}
          tabIndex={0}
          onKeyDown={onKeys}
          onBlur={() => setPointed(null)}
          onScroll={() => setPointed(null)}
          onPointerOver={onPointer}
          onClick={(event) => {
            const day = cellAt(event)?.dataset.day;
            if (day) onChoose(day === chosen ? null : day);
          }}
        >
          <div className="heat__grid">
            {monthMarks(days).map((item) => (
              <span key={item.day} className="heat__month" style={{ gridColumnStart: item.week + 1 }} aria-hidden>
                {month(item.day)}
              </span>
            ))}
            {days.map((item) => (
              <span
                key={item.day}
                className="heat__slot"
                data-day={item.day}
                data-level={heatLevel(item, measure)}
                data-range={period.edges(item)}
                data-on={item.day === pointed?.day || undefined}
                data-chosen={item.day === chosen || undefined}
                style={{ gridColumn: item.week + 1, gridRow: item.weekday + 2 }}
              >
                <i />
              </span>
            ))}
          </div>
        </div>
      </div>
      <figcaption className="heat__legend">
        <span className={names.muted}>{t('usage.calendar_hint')}</span>
        <span className="heat__range">{t('usage.counted_days')}</span>
        {!tokens && days.some((item) => heatLevel(item, measure) === 'unknown') && (
          <span className="heat__unknown">{t(source === 'talks' ? 'usage.would_unknown' : 'usage.unknown')}</span>
        )}
        <span className="heat__scale">
          <span className={names.muted}>{t(unit)} · {t('usage.less')}</span>
          {[0, 1, 2, 3, 4].map((level) => (
            <span key={level} className="heat__slot" data-level={level}>
              <i />
            </span>
          ))}
          <span className={names.muted}>{t('usage.more')}</span>
        </span>
      </figcaption>
      {shown && pointed && (
        <span
          className="bars__tip heat__tip"
          data-side={pointed.left ? 'left' : 'right'}
          data-above={pointed.above || undefined}
          style={{ left: pointed.x, top: pointed.y }}
          role="status"
        >
          <About {...{ item: shown, source, measure }} />
          {!period.includes(shown.day) && <span>{t('usage.outside_period')}</span>}
        </span>
      )}
    </figure>
  );
}

function About({ item, source, measure }: { item: CalendarDay; source: UsageSource; measure: Measure }) {
  const { t, day, money, compact, number } = useI18n();
  const { sum, value } = item;
  const amount = () => {
    if (!sum) return t('usage.unused_day');
    if (measure === 'tokens') return t('usage.tokens', { count: value, number: compact(value) });
    const kind = costKind(sum);
    const cost = money(sum.cost);
    // Nobody has paid that.
    if (source === 'talks') return t(kind === 'unknown' ? 'usage.would_unknown' : kind === 'part' ? 'usage.would_least' : 'usage.would', { cost });
    if (kind === 'unknown') return t('usage.unknown');
    if (kind === 'part') return t('usage.at_least', { cost });
    // Agents run in a cloud. What costs nothing there is paid by a subscription.
    return sum.cost ? cost : t(source === 'agents' ? 'usage.by_plan' : 'usage.free');
  };
  return (
    <>
      <strong>{amount()}</strong>
      {measure === 'tokens' && sum && costKind(sum) === 'unknown' && (
        <span>{t(source === 'talks' ? 'usage.would_unknown' : 'usage.unknown')}</span>
      )}
      <span>
        {day(item.day)}
        {sum && ` · ${t('usage.requests', { count: sum.requests, number: number(sum.requests) })}`}
      </span>
    </>
  );
}
