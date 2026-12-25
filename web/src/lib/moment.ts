/** The time of day, and in front of it the day if it was not today. Both times are in seconds. */
export function momentText(at: number, now: number, language: string) {
  const [then, today] = [new Date(at * 1000), new Date(now * 1000)];
  const time = { hour: '2-digit', minute: '2-digit' } as const;
  const midnight = (date: Date) => new Date(date.getFullYear(), date.getMonth(), date.getDate()).getTime();
  // Two days a year have an hour more or less.
  const days = Math.round((midnight(today) - midnight(then)) / 86_400_000);
  const clock = new Intl.DateTimeFormat(language, time).format(then);
  if (days === 0) return clock;
  if (days === 1) return `${new Intl.RelativeTimeFormat(language, { numeric: 'auto' }).format(-1, 'day')} ${clock}`;
  return new Intl.DateTimeFormat(language, { month: 'short', day: 'numeric', ...time }).format(then);
}
