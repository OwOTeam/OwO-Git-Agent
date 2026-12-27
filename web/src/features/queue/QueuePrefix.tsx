import { useI18n } from '../../i18n';
import { Address } from '../Address';

const PREFIX = 'owo-git-agent queue --';

/** What to write before a command so that it waits for its turn. */
export function QueuePrefix() {
  const { t } = useI18n();
  return <Address command text={`${PREFIX} ${t('queue.your_command')}`} label={t('queue.copy')} copied={`${PREFIX} `} />;
}
