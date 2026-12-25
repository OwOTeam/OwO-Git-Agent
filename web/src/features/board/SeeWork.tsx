import { Activity } from 'lucide-react';
import type { Agent } from '../../api/types';
import { useI18n } from '../../i18n';
import type { BoardState } from '../../logic/board';
import { useKit } from '../../parts/kit';

/** From a card to what the conversation behind it did. */
export function SeeWork({ state, agent, talk }: { state: BoardState; agent: Agent; talk: string }) {
  const { t } = useI18n();
  const { Button } = useKit();
  return (
    <Button
      icon={Activity}
      onClick={() => {
        state.open(null);
        state.parts.visit({ agent, id: talk });
      }}
    >
      {t('talks.see')}
    </Button>
  );
}
