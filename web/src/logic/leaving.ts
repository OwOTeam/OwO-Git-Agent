import { useRef } from 'react';
import { api } from '../api/client';
import { useI18n } from '../i18n';
import { desktop } from '../lib/desktop';
import { useHeldNow } from './requests';
import { useShell } from './shell';

/** The service answers at once, or it does not work any more. Nobody should have to wait for that to leave. */
const ANSWERS = 3_000;

/** What ending the service breaks off, by the names it gives. */
const BROKEN_OFF: Record<string, string> = {
  git: 'leave.git',
  answers: 'leave.answers',
  tasks: 'leave.tasks',
  terminals: 'leave.terminals',
  text: 'leave.text',
};

/** Leaves the program: first the service ends, then the window closes. Asks only if something would be broken off. */
export function useLeave() {
  const { t, number } = useI18n();
  const { confirm } = useShell();
  const heldNow = useHeldNow();
  const leaving = useRef(false);

  const brokenOff = async () => {
    const [reasons, held] = await Promise.all([
      api.get<{ reasons: string[] }>('/unfinished').then((found) => found.reasons),
      heldNow(),
    ]);
    const known = reasons.flatMap((reason) => (BROKEN_OFF[reason] ? [t(BROKEN_OFF[reason])] : []));
    return held ? [...known, t('settings.quit_held', { count: held, number: number(held) })] : known;
  };
  return async () => {
    desktop?.heard?.();
    if (leaving.current) return desktop?.show();
    leaving.current = true;
    try {
      const lost = await within(brokenOff(), []);
      if (lost.length) {
        // From the tray, nobody would see the question.
        desktop?.show();
        const agreed = await confirm({
          title: t('leave.title'),
          lines: [t('leave.text_before')],
          items: lost,
          confirm: t('desktop.quit'),
          danger: true,
        });
        if (!agreed) return;
      }
      await within(api.post('/quit'), null);
      desktop?.close('quit');
    } finally {
      leaving.current = false;
    }
  };
}

/** What comes too late, or not at all, counts as `other`. */
function within<T>(answer: Promise<T>, other: T): Promise<T> {
  const late = new Promise<T>((done) => setTimeout(done, ANSWERS, other));
  return Promise.race([answer.catch(() => other), late]);
}
