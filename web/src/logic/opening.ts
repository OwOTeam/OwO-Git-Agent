import { useEffect, useState } from 'react';
import { useI18n } from '../i18n';
import { inLanguage, sectionOf } from '../lib/changelog';
import { later } from '../lib/later';
import { useResource } from '../lib/useResource';
import { isCovered } from '../lib/windows';

const SEEN = 'owo-edition-seen';

/**
 * Whether the page is free for what comes up by itself. Whoever closes the
 * window right after opening it is asked about that first.
 */
export function useFreePage() {
  const [isFree, setFree] = useState(() => !isCovered());
  useEffect(() => {
    if (isFree) return;
    const timer = setInterval(() => setFree(!isCovered()), 200);
    return () => clearInterval(timer);
  }, [isFree]);
  return isFree;
}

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
