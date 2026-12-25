import { Loader2 } from 'lucide-react';
import type { WorkActor } from '../../api/types';
import { useI18n } from '../../i18n';
import { useKit } from '../../parts/kit';

/** Whether somebody is at work. Nothing is said about one that has been quiet for long. */
export function Presence({ actor }: { actor: WorkActor }) {
  const { t } = useI18n();
  const { Tag } = useKit();
  const { going, presence } = actor;
  if (presence === 'busy' && going) {
    return (
      <Tag tone="active" icon={Loader2}>
        {t('talks.is_busy')}
      </Tag>
    );
  }
  return presence === 'idle' || presence === 'recent' ? <Tag>{t(`talks.is_${presence}`)}</Tag> : null;
}
