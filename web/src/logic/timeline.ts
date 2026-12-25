import { useState } from 'react';
import { api } from '../api/client';
import type { Project, TimeRow, Timeline } from '../api/types';
import { useI18n } from '../i18n';
import { axisOf, lengthOf, pieces, RANGES, ticksOf, widthOf, within, type Range, type Stretch } from '../lib/timeline';
import { sameContent, useResource } from '../lib/useResource';
import { talkName } from './cardWords';

const FRESH = 30_000;
const RANGE = 'owo-board-times';
/** Times that are read out for one conversation. */
const NAMED = 5;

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
  const width = widthOf(range, axis);

  const moment = new Intl.DateTimeFormat(language, { dateStyle: range === 'today' ? undefined : 'medium', timeStyle: 'short' });
  const when = ({ from, to }: Stretch) => moment.formatRange(from, to);
  /** An act without an end is a moment, which is not nothing. */
  const long = (stretches: Stretch[]) => {
    const seconds = lengthOf(stretches);
    return seconds < 60 ? t('talks.time_moment') : span(seconds);
  };
  const titleOf = (id: string, agent: string) => rows.find((row) => row.id === id && row.agent === agent);

  const lines = rows.flatMap((row): TimeLine[] => {
    const busy = within(row.busy, axis);
    if (!busy.length) return [];
    const clashes = row.clashes.flatMap(({ agent, id, times }) => {
      const other = titleOf(id, agent);
      const own = within(times, axis);
      return other && own.length ? [{ own, text: t('talks.time_clash', { title: talkName(other, t), time: long(own) }) }] : [];
    });
    const named = busy.slice(-NAMED).map(when);
    const rest = busy.length - named.length;
    return [
      {
        row,
        busy: pieces(busy, axis, width),
        clashes: clashes.flatMap(({ own }) => pieces(own, axis, width)),
        words: [t('talks.time_busy', { time: long(busy) }), ...clashes.map(({ text }) => text)],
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
    ticks: ticksOf(axis, width),
    lines,
    when,
  };
}
