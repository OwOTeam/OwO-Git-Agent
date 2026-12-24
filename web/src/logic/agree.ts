import { useCallback } from 'react';
import { useI18n } from '../i18n';
import { useShell, type Question } from './shell';

/** Long lists of files say less than their start and their length. */
const SHOWN = 8;

export const someOf = (names: string[]) => (names.length > SHOWN ? [...names.slice(0, SHOWN), '…'] : names);

/**
 * Asks before anything in the view with the changes happens. Nothing is lost
 * by these actions, so the question can be switched off in the settings.
 * Actions that take something away ask in any case, with `confirm`.
 */
export function useAgree() {
  const { settings, confirm } = useShell();
  const { confirm_changes: wanted } = settings;
  return useCallback(
    async (question: Question) => !wanted || (await confirm({ ...question, easy: true })),
    [wanted, confirm],
  );
}

/** Asks before something typed is thrown away, because it cannot come back. */
export function useDiscard() {
  const { t } = useI18n();
  const { confirm } = useShell();
  return () =>
    confirm({
      title: t('file.discard_title'),
      lines: [t('typed.discard_text')],
      confirm: t('file.discard'),
      danger: true,
    });
}
