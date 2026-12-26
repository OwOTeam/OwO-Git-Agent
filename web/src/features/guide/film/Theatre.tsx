import type { Showing } from '../../../logic/guide';
import { More } from './More';
import { Player } from './Player';

interface Props {
  /** Null: the film is over, and there is more to choose from. */
  showing: Showing | null;
  onSkip: () => void;
}

/** What is loaded only for the film: the scenes bring a good part of the program with them. */
export default function Theatre({ showing, onSkip }: Props) {
  return showing ? <Player key={showing.run} showing={showing} onSkip={onSkip} /> : <More />;
}
