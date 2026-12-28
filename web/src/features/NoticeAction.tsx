import { RefreshCw } from 'lucide-react';
import type { Notice } from '../lib/notices';
import { useNoticeSyncReason } from '../logic/transfers';
import { useKit } from '../parts/kit';

export function NoticeAction({ action, dismiss }: { action: NonNullable<Notice['action']>; dismiss: () => void }) {
  const { Button } = useKit();
  const reason = useNoticeSyncReason(action);
  return (
    <Button icon={action.retry ? RefreshCw : undefined} disabledReason={reason} onClick={() => { action.run(); dismiss(); }}>
      {action.label}
    </Button>
  );
}
