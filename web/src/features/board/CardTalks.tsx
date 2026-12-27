import { MessageSquare } from 'lucide-react';
import type { Card, Project } from '../../api/types';
import { useI18n } from '../../i18n';
import type { BoardState } from '../../logic/board';
import { sourceName } from '../../logic/cardWords';
import { useOpenTalk } from '../../logic/talk';
import { useKit } from '../../parts/kit';
import { CodeText } from '../code';
import { SeeWork } from './SeeWork';
import './board.css';

interface Props {
  project: Project;
  card: Card;
  state: BoardState;
  /** Closes the window of the card, and keeps what was typed there. */
  leave: () => Promise<boolean>;
}

/** In the window of a card: what was said in each conversation, over the whole width, and below it the ways there. */
export function CardTalks({ project, card, state, leave }: Props) {
  const { t, dateTime } = useI18n();
  const { Button, names } = useKit();
  const talk = useOpenTalk(project);
  return (
    <ul className="card-talks">
      {card.sources.map((source) => (
        <li key={source.talk + source.quote}>
          <strong><CodeText text={source.title || t('board.untitled')} inline /></strong>
          <span className={names.muted}>
            {sourceName(card, source, t)} · {dateTime(source.at)}
          </span>
          <p className="prose"><CodeText text={source.quote} /></p>
          <div className={names.row}>
            <SeeWork state={state} agent={source.agent} talk={source.talk} leave={leave} />
            <Button icon={MessageSquare} onClick={() => void talk.open(source)}>
              {t('talk.go_on')}
            </Button>
          </div>
        </li>
      ))}
    </ul>
  );
}
