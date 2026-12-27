import { CircleAlert } from 'lucide-react';
import { useI18n } from '../../i18n';
import { useKit } from '../../parts/kit';

/** That little or nothing is left. */
export function LevelTag({ level }: { level: 'low' | 'empty' }) {
  const { t } = useI18n();
  const { Tag } = useKit();
  return (
    <Tag tone={level === 'empty' ? 'problem' : 'warning'} icon={CircleAlert}>
      {t(`quota.${level}`)}
    </Tag>
  );
}
