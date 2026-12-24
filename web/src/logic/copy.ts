import { useI18n } from '../i18n';
import { useShell } from './shell';

/** Puts a text on the clipboard and says so. */
export function useCopy() {
  const { t } = useI18n();
  const { notify } = useShell();
  return async (text: string, title = t('menu.copied')) => {
    await navigator.clipboard.writeText(text);
    notify({ tone: 'ok', title });
  };
}
