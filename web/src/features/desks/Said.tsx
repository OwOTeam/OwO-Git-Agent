import { Answer } from '../chats/Answer';
import '../chats/chats.css';

/** Words of a user or an agent, with their lists and headings instead of signs. */
export const Said = ({ text }: { text: string }) => (
  <div className="desk-said" data-copyable>
    <Answer text={text} />
  </div>
);
