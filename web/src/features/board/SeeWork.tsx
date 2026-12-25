import { Activity } from 'lucide-react';
import type { Agent } from '../../api/types';
import { useI18n } from '../../i18n';
import type { BoardState } from '../../logic/board';
import { useKit } from '../../parts/kit';

interface Props {
  state: BoardState;
  agent: Agent;
  talk: string;
  /** Closes the window of the card, and keeps what was typed there. */
  leave: () => Promise<boolean>;
}

/** From a card to what the conversation behind it did. */
export function SeeWork({ state, agent, talk, leave }: Props) {
  const { t } = useI18n();
  const { Button } = useKit();
  return (
    <Button
      icon={Activity}
      onClick={() => void leave().then((isSaved) => isSaved && state.parts.visit({ agent, id: talk }))}
    >
      {t('talks.see')}
    </Button>
  );
}
