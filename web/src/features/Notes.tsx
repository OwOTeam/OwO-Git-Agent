import { useI18n } from '../i18n';
import { Prose } from './preview/Prose';

/** What a version brought, in Chinese or in English (`lib/changelog.ts`). A screen reader has to know which. */
export function Notes({ text }: { text: string }) {
  const { language } = useI18n();
  return (
    <div lang={language === 'zh-CN' ? undefined : 'en'}>
      <Prose text={text} />
    </div>
  );
}
