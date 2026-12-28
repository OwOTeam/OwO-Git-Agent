import { useState } from 'react';
import { api } from '../api/client';
import type { Project, TimeRow, Timeline } from '../api/types';
import { useI18n } from '../i18n';
import { axisOf, lengthOf, partOf, pieces, RANGES, ticksOf, widthOf, within, type Range, type Stretch, type Tick } from '../lib/timeline';
import { sameContent, useResource } from '../lib/useResource';
import { talkName } from './cardWords';

const FRESH = 30_000;
const RANGE = 'owo-board-times';
/** Times that are read out for one conversation. */
const NAMED = 5;

/** Before the first full hour there is still room to tell the minutes. The last label ends at the right edge. */
export function todayTicks({ from, to }: Stretch): Tick[] {
  const minutes = (to - from) / 60_000;
  const step = [1, 2, 5, 10, 15, 20, 30, 60, 120, 180, 240].find((n) => n * 7 >= minutes) ?? 240;
  const ticks: Tick[] = [];
  for (let minute = 0; minute <= minutes - Math.max(1, minutes / 5); minute += step) {
    ticks.push({ at: from + minute * 60_000, isDay: false });
  }
  return [...ticks, { at: to, isDay: false }];
}

/** Leave some room after the last activity, even if it is weeks before today. */
export function openingPosition(lines: Pick<TimeLine, 'busy'>[], axis: Stretch, track: number, room: number) {
  const latest = lines.reduce((last, { busy }) => Math.max(last, busy.at(-1)?.to ?? axis.from), axis.from);
  return Math.max(0, Math.min(track - room, partOf(latest, axis) * track - room * 0.8));
}

export interface TimeLine {
  row: TimeRow;
  busy: Stretch[];
  clashes: Stretch[];
  /** How long it was at work, and in whose way. */
  words: string[];
  /** The same as the picture, in words. */
  label: string;
}

/** When everybody was at work, in the range that was chosen last. */
export function useTimeline(project: Project, read: string[]) {
  const { t, language, span } = useI18n();
  const [range, setRange] = useState<Range>(() => RANGES.find((one) => one === localStorage.getItem(RANGE)) ?? 'today');
  const url = `/projects/${project.id}/board/timeline`;
  const lately = range === 'all' ? 'all' : 'week';
  const found = useResource(`${url} ${lately} ${read.join()}`, () => api.get<Timeline>(url, { lately }), FRESH, sameContent);
  const rows = found.data?.rows ?? [];
  const axis = axisOf(range, rows, Date.now());
  // Keep the most recent hours as legible as today, even across a midnight or after a long break.
  const width = widthOf(range === 'all' ? 'today' : range, axis);

  const moment = new Intl.DateTimeFormat(language, { dateStyle: range === 'today' ? undefined : 'medium', timeStyle: 'short', hourCycle: 'h23' });
  const when = ({ from, to }: Stretch) => moment.formatRange(from, to);
  /** An act without an end is a moment, which is not nothing. */
  const long = (stretches: Stretch[]) => {
    const seconds = lengthOf(stretches);
    return seconds < 60 ? t('talks.time_moment') : span(seconds);
  };
  const withClock = (text: string, stretches: Stretch[]) =>
    range === 'today' && stretches.length === 1 ? `${text} · ${when(stretches[0]!)}` : text;
  const titleOf = (id: string, agent: string) => rows.find((row) => row.id === id && row.agent === agent);

  const lines = rows.flatMap((row): TimeLine[] => {
    const busy = within(row.busy, axis);
    if (!busy.length) return [];
    const clashes = row.clashes.flatMap(({ agent, id, times }) => {
      const other = titleOf(id, agent);
      const own = within(times, axis);
      if (!other || !own.length) return [];
      const text = t('talks.time_clash', { title: talkName(other, t), time: long(own) });
      return [{ own, text: withClock(text, own) }];
    });
    const named = busy.slice(-NAMED).map(when);
    const rest = busy.length - named.length;
    return [
      {
        row,
        busy: pieces(busy, axis, width),
        clashes: clashes.flatMap(({ own }) => pieces(own, axis, width)),
        words: [withClock(t('talks.time_busy', { time: long(busy) }), busy), ...clashes.map(({ text }) => text)],
        label: [...named, ...(rest > 0 ? [t('talks.time_more', { count: rest })] : [])].join(', '),
      },
    ];
  });
  return {
    found,
    range,
    show: (next: Range) => {
      localStorage.setItem(RANGE, next);
      setRange(next);
    },
    axis,
    width,
    ticks: range === 'today' ? todayTicks(axis) : ticksOf(axis, width),
    lines,
    when,
  };
}
