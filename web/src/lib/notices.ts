import { useLayoutEffect, useRef } from 'react';
import type { SyncKind } from '../api/transfers';
import type { Program } from '../api/types';
import { LANGUAGES, translate } from '../i18n';
import { useTopWindow } from './windows';

export interface Notice {
  id: number;
  /**
   * `ok`: what was asked for is done. `info`: nothing was done, or it has only begun.
   * `attention`: something has to be decided. The colours are in `parts/results.ts`.
   */
  tone: 'ok' | 'info' | 'attention' | 'problem';
  title: string;
  /** The names at the time of the failure, even if another project is open by now. */
  project?: string;
  operation?: string;
  /** For the two states of one switch. */
  replace?: string;
  /** Below the title, in small letters: which project, how much, how long. */
  note?: string;
  /** A sentence or two about what it means. */
  text?: string;
  detail?: string;
  /** What to know before pressing the button. */
  foot?: string;
  action?: { label: string; sync?: { project: string; kind: SyncKind }; run: () => void };
  /** The service sends the system notification. This one offers the two answers. */
  reserve?: { agent: Program; reset: string };
  /** Waits until it was read, as problems always do. */
  stays?: boolean;
  /** Its details are unfolded. */
  open?: boolean;
  /** It is not shown any more and only holds its place for those below it. */
  gone?: boolean;
}

/** So many are shown at once. */
const MOST = 3;
/** The same with places that are only held, so that new ones do not end up below the window. */
const ROWS = 4;

/** Milliseconds until it goes away by itself. Problems may need to be read twice, so they stay. */
export function timeFor({ tone, stays, action, text }: Notice): number | null {
  if (tone === 'problem' || stays) return null;
  if (action || text) return 12_000;
  return tone === 'ok' ? 2_000 : 4_000;
}

/** Replacement keeps its old row, so the newest message need not be the last one. */
export const latestNotice = (all: Notice[]) => Math.max(0, ...all.map(({ id }) => id));

/** Hide older messages until the window closes. A nested window has its own starting point. */
export function useWindowNotices(all: Notice[]): Notice[] {
  const top = useTopWindow();
  const cutoffs = useRef(new WeakMap<HTMLDialogElement, number>());
  useLayoutEffect(() => {
    if (top && !cutoffs.current.has(top)) cutoffs.current.set(top, latestNotice(all));
  }, [all, top]);
  if (!top) return all;
  // On first render the whole current list belongs to the window underneath.
  const after = cutoffs.current.get(top) ?? Infinity;
  return all.filter(({ id }) => id > after);
}

/** Nothing below it moves up: somebody may be about to press a button there. */
export function without(all: Notice[], id: number): Notice[] {
  const left = all.map((one) => (one.id === id ? { ...one, gone: true } : one));
  return left.slice(0, left.findLastIndex((one) => !one.gone) + 1);
}

// Older callers only send the translated title. Pair only these exact templates
// and keep separate switches (e.g. Claude and Codex) independent.
const pairs = [
  ['sources.allowed', 'sources.stopped'],
  ['plan.tools_on', 'plan.tools_off'],
  ['follow.connected', 'follow.disconnected'],
  ['hold.connected', 'hold.disconnected'],
  ['hook.is_on', 'hook.is_off'],
  ['rule_change.done_on', 'rule_change.done_off'],
] as const;
const switches = pairs.flatMap((keys) =>
  LANGUAGES.flatMap(({ id }) => keys.map((key) => {
    const [start = '', end] = translate(id, key).split(/\{\{names?\}\}/);
    return { group: keys[0], start, end };
  })),
);

function setting(one: Notice) {
  if (one.replace) return one.replace;
  if (one.tone !== 'ok') return;
  for (const { group, start, end } of switches) {
    if (end === undefined) {
      if (one.title === start) return group;
    } else if (one.title.startsWith(start) && one.title.endsWith(end)) {
      return group + ':' + one.title.slice(start.length, one.title.length - end.length);
    }
  }
}

/** Comes below the others, for the same reason. The same message again takes the place of the first. */
export function withNew(all: Notice[], next: Notice): Notice[] {
  if (next.tone === 'problem' && next.project && next.operation) {
    next = { ...next, note: [next.project, next.operation, next.note].filter(Boolean).join(' · ') };
  }
  const key = setting(next);
  const same = all.findIndex(
    (one) => !one.gone && one.note === next.note && (key ? setting(one) === key : one.title === next.title),
  );
  if (same >= 0) return all.with(same, next);
  const shown = all.filter((one) => !one.gone);
  const left = shown.length < MOST ? all : without(all, shown[0]!.id);
  return [...(left.length < ROWS ? left : left.filter((one) => !one.gone)), next];
}
