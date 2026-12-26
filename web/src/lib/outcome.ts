import type { WorkActor } from '../api/types';
import { isHelper } from './actors';

/** What a list says about somebody, in one word. `halted` is a helper that asks: whoever sent it reads that, not the user. */
export type How = 'working' | 'permission' | 'asked_you' | 'question' | 'left' | 'unfinished' | 'halted' | 'stopped' | 'done' | 'failed' | 'unclear';

/** The rule itself is in the service, and its desk shows the same. This only finds the word for it. */
export function howOf(actor: WorkActor): How {
  if (!actor.outcome) return 'working';
  const { state, doing } = actor.outcome;
  if (state === 'done' || state === 'failed' || state === 'unclear') return state;
  switch (doing.kind) {
    case 'wants_permission':
      return 'permission';
    case 'asked_you':
    case 'left':
    case 'unfinished':
    case 'stopped':
      return doing.kind;
    case 'asks':
    case 'shows_plan':
    case 'asked':
      return isHelper(actor) ? 'halted' : 'question';
    default:
      return 'unclear';
  }
}
