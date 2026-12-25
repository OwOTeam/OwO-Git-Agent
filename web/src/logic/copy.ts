import { useI18n } from '../i18n';
import { toClipboard } from '../lib/clipboard';
import { useShell } from './shell';

/** Puts a text on the clipboard and says so. */
export function useCopy() {
  const { t } = useI18n();
  const { notify } = useShell();
  return async (text: string, title = t('menu.copied')) => {
    await toClipboard(text);
    notify({ tone: 'ok', title });
  };
}
