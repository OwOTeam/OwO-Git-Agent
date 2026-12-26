import { useI18n } from '../i18n';
import { Prose } from './preview/Prose';

/** What a version brought, in Chinese or in English (`lib/changelog.ts`). A screen reader has to know which.
    It can be longer than its window, so the keyboard has to get into it to scroll. */
export function Notes({ text }: { text: string }) {
  const { t, language } = useI18n();
  return (
    <div role="region" aria-label={t('update.notes')} tabIndex={0} lang={language === 'zh-CN' ? undefined : 'en'}>
      <Prose text={text} />
    </div>
  );
}
