import { MessageSquareReply } from 'lucide-react';
import { useI18n } from '../../i18n';
import type { DesksState } from '../../logic/desks';
import { useKit } from '../../parts/kit';

/** Agents do not say when the user has answered them, so the user can. Without a tick: with one it looks like a state. */
export function AnsweredButton({ state, who, since }: { state: DesksState; who: string; since: number }) {
  const { t } = useI18n();
  const { Button } = useKit();
  const { answer, find } = state;
  const desk = find(who);
  if (!desk) return null;
  return (
    <Button icon={MessageSquareReply} busy={answer.busy} onClick={() => void answer.answered(desk, since)}>
      {t('desks.answered')}
    </Button>
  );
}
