import { addDays, type CalendarDay, type Measure } from '../../lib/calendar';
import { costKind, type Period } from '../../lib/usage';

/** Compare amounts only where there is one. An unpriced day can still have a known token count. */
export function heatLevel({ sum, level }: CalendarDay, measure: Measure) {
  return measure === 'cost' && sum && costKind(sum) === 'unknown' ? 'unknown' : level;
}

/** The calendar has whole weeks. The total starts exactly the selected number of days back, including today. */
export function totalPeriod(to: string, period: Period) {
  const from = addDays(to, 1 - period);
  const firstWeek = addDays(from, 7);
  const lastWeek = addDays(to, -7);
  const includes = (day: string) => day >= from && day <= to;
  // Outline only edges that have no neighbour in the total. Weeks run from Monday to Sunday, downwards.
  function edges({ day, weekday }: CalendarDay) {
    if (!includes(day)) return undefined;
    return [
      (weekday === 0 || day === from) && 'top',
      (weekday === 6 || day === to) && 'bottom',
      day < firstWeek && 'left',
      day > lastWeek && 'right',
    ].filter(Boolean).join(' ');
  }
  return { from, to, includes, edges };
}
