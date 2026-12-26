import { useState } from 'react';
import { useI18n } from '../i18n';
import { inLanguage, sectionOf } from '../lib/changelog';
import { later } from '../lib/later';
import { useResource } from '../lib/useResource';

const SEEN = 'owo-edition-seen';

/** Says at each start which edition this is. A page that is only loaded again belongs to the same start. */
export function useEdition() {
  const [isSeen, setSeen] = useState(() => sessionStorage.getItem(SEEN) !== null);
  const see = () => {
    setSeen(true);
    try {
      sessionStorage.setItem(SEEN, '');
    } catch {
      // Full. Then it comes again after the page was loaded again.
    }
  };
  return { isSeen, see };
}

/** What a version brought. The change log is part of the program, so this needs no internet. */
export function useWhatIsNew(version: string) {
  const { language } = useI18n();
  const log = useResource('changelog', async () => (await later(() => import('../../../docs/CHANGELOG.md?raw'))).default);
  return { ...log, notes: log.data ? inLanguage(sectionOf(log.data, version), language) : '' };
}
