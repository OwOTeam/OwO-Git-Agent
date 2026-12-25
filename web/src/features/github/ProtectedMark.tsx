import { ShieldCheck } from 'lucide-react';
import { useI18n } from '../../i18n';
import { useKit } from '../../parts/kit';

/** GitHub protects this branch. `name` is the one it has there. */
export function ProtectedMark({ name }: { name: string }) {
  const { t } = useI18n();
  const { Tag } = useKit();
  return (
    <Tag icon={ShieldCheck} title={t('branch_rule.mark_title', { branch: name })}>
      {t('branch_rule.mark')}
    </Tag>
  );
}
