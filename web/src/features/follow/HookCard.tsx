import { useI18n } from '../../i18n';
import { useKit } from '../../parts/kit';
import { HookList } from './HookList';

/** In the settings: which agents outside of this program tell it what they do. */
export function HookCard() {
  const { t } = useI18n();
  const { Card, names } = useKit();
  return (
    <Card title={t('follow.title')}>
      <p>{t('follow.text')}</p>
      <p className={names.muted}>{t('follow.each_project')}</p>
      <HookList kind="follow" label={t('follow.title')} />
    </Card>
  );
}
