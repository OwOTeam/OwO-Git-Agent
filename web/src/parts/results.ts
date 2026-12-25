import { Ban, Check, CircleAlert, CircleX, Clock, Hand, Info, Loader2, SkipForward, TriangleAlert, type LucideIcon } from 'lucide-react';
import type { RunState, UseOutcome } from '../api/types';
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
