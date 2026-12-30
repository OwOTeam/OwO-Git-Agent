import type { WorkActor } from '../api/types';
import { useI18n } from '../i18n';
import { isHelper } from '../lib/actors';
import { howOf, type How } from '../lib/outcome';
import { useDeskWords } from './deskWords';

export interface Came {
  how: How;
  label: string;
  /** Orange: the user has something to do about it, and still can. */
  waits: boolean;
  /** What the label means here, in a sentence. Nothing at work, where the row says what it does. */
  why: string | null;
  /** Extra explanation shown in the tooltip only, when the row already has a line of its own. */
  hint?: string;
  /** That sentence has news, such as the question. It is worth a line where there is room. */
  hasNews: boolean;
}

/** Whether somebody is at work, or how the last turn came out, in the language of the user. */
export function useOutcome() {
  const { t } = useI18n();
  const words = useDeskWords([]);
  return (actor: WorkActor): Came => {
    const how = howOf(actor);
    const { doing, state, waits = false } = actor.outcome ?? {};
    const said = doing ? words.doing(doing, Date.now() / 1000, state) : '';
    const about = (label: string, why: string | null = null, hasNews = false, hint?: string): Came => ({ how, label, waits, why, hint, hasNews });
    switch (how) {
      case 'working':
        return about(t('talks.is_busy'));
      case 'permission':
        return about(said);
      case 'asked_you':
        return about(t('talks.asked_you'));
      case 'question':
        return about(t(waits ? 'talks.how_question' : 'desks.maybe_question'), said, true, waits ? undefined : t('desks.maybe_question_hint'));
      case 'halted':
        return about(t('desks.state_halted'), said || null, Boolean(said));
      case 'failed':
        return about(t('desks.state_failed'), said, true);
      case 'done':
        return about(t('desks.state_done'), t('talks.why_done'));
      case 'unclear':
        return about(t('talks.how_unclear'), t('talks.why_unclear'));
      case 'left':
        // Nobody can go on with a helper.
        return about(said, t(isHelper(actor) ? 'talks.why_left_helper' : 'talks.why_left'));
      case 'unfinished':
      case 'stopped':
        return about(said, t(`talks.why_${how}`));
    }
  };
}
