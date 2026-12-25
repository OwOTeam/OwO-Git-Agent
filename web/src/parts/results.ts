import {
  Ban,
  Check,
  CircleAlert,
  CircleQuestionMark,
  CircleX,
  Clock,
  Equal,
  Ellipsis,
  Hand,
  Hourglass,
  Info,
  Loader2,
  Minus,
  SkipForward,
  TriangleAlert,
  type LucideIcon,
} from 'lucide-react';
import type { Mood } from '../api/pace';
import type { RunState, UseOutcome } from '../api/types';
import type { ItemState, SeatState } from '../lib/desks';
import type { Tone } from './kit';

export interface Look {
  icon: LucideIcon;
  tone: Tone;
}

/**
 * How anything ended, the same wherever it is shown: green has passed, red has
 * failed, grey is over without a result, and orange waits for somebody. The
 * owner decided these colours.
 */
export const RESULTS = {
  waiting: { icon: Clock, tone: 'plain' },
  approval: { icon: Hand, tone: 'warning' },
  running: { icon: Loader2, tone: 'active' },
  passed: { icon: Check, tone: 'good' },
  failed: { icon: CircleX, tone: 'problem' },
  cancelled: { icon: Ban, tone: 'over' },
  skipped: { icon: SkipForward, tone: 'over' },
} as const satisfies Record<RunState, Look>;

/**
 * One step of an agent or a model. When a step does not work, they try
 * something else, so it is no failure of the whole and stays orange.
 */
export const STEPS = {
  running: RESULTS.running,
  done: RESULTS.passed,
  failed: { icon: TriangleAlert, tone: 'warning' },
  refused: RESULTS.cancelled,
} as const satisfies Record<UseOutcome, Look>;

/** The message after an action: green has worked, red has not, orange has to be decided. */
export const MESSAGES = {
  ok: RESULTS.passed,
  info: { icon: Info, tone: 'plain' },
  attention: { icon: TriangleAlert, tone: 'warning' },
  problem: { icon: CircleAlert, tone: 'problem' },
} as const satisfies Record<'ok' | 'info' | 'attention' | 'problem', Look>;

/** A desk. Orange is only for what the user has to do: a failure is red, and whoever leads learns of it first. */
export const DESKS = {
  working: { icon: Ellipsis, tone: 'active' },
  in_line: { icon: Hourglass, tone: 'plain' },
  your_turn: { icon: RESULTS.approval.icon, tone: 'decide' },
  done: RESULTS.passed,
  halted: { icon: Minus, tone: 'over' },
  failed: RESULTS.failed,
  unclear: { icon: CircleQuestionMark, tone: 'over' },
  absent: { icon: Minus, tone: 'over' },
} as const satisfies Record<SeatState, Look>;

/** What goes on beside a desk. The same pictures, without words. */
export const DESK_ITEMS = {
  running: DESKS.working,
  waiting: DESKS.in_line,
  done: DESKS.done,
  failed: DESKS.failed,
  stopped: DESKS.halted,
  unclear: DESKS.unclear,
} as const satisfies Record<ItemState, Look>;

/** Whether a limit lasts until it comes back. Yellow is just enough; orange stays for what waits for the user. */
export const PACES = {
  unclear: { icon: CircleQuestionMark, tone: 'plain' },
  enough: { icon: Check, tone: 'good' },
  tight: { icon: Equal, tone: 'tag' },
  short: { icon: TriangleAlert, tone: 'problem' },
  empty: { icon: Ban, tone: 'problem' },
} as const satisfies Record<Mood, Look>;
