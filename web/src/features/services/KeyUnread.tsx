import { ApiError } from '../../api/client';
import { useKit } from '../../parts/kit';

const UNREAD = new ApiError('key_unreadable');

/** Instead of "there is no key", which nobody can say as long as the keyring does not answer. */
export function KeyUnread({ onRetry }: { onRetry: () => Promise<void> }) {
  const { Problem } = useKit();
  return <Problem error={UNREAD} onRetry={() => void onRetry()} />;
}
