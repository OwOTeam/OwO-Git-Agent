import { ShieldCheck } from 'lucide-react';
import { useI18n } from '../i18n';
import { useShell } from '../logic/shell';
import { useKit } from '../parts/kit';

/** A refusal leads to the same settings, including when a tool is in front. */
export function PermissionLink({ onClose }: { onClose?: () => void }) {
  const { t } = useI18n();
  const { openSettings } = useShell();
  const { Button } = useKit();
  return (
    <Button
      icon={ShieldCheck}
      kind="quiet"
      onClick={() => {
        onClose?.();
        openSettings('permissions');
      }}
    >
      {t('permissions.open')}
    </Button>
  );
}
