import type { questionOf } from './questions';
import { memo, useId, type CSSProperties } from 'react';
import { CodeText } from '../code';
import type { Desk } from '../../api/desks';
import { useI18n } from '../../i18n';
import type { DeskLook } from '../../lib/desks';
import type { Nickname } from '../../lib/nicknames';
import { sameContent } from '../../lib/useResource';
import type { DeskWords } from '../../logic/deskWords';
import { DeskNick } from './DeskNick';
import { Face } from './Face';
import { StateTag, Steps, Tally } from './Marks';

interface Props {
  question?: ReturnType<typeof questionOf>;
  desk: Desk;
  look: DeskLook;
  words: DeskWords;
  /** It can change with the names of the others. */
  name: string;
  /** On the plate at the edge of the desk. It never changes. */
  nick: Nickname;
  /** What it does, in words that may change with the minutes. */
  doing: string;
  /** Whoever sent it, if that is not the one all lines come from. */
  sender: string;
  /** How old it is what the desk says. Empty if that needs no words. */
  age: string;
  tint: string;
  isLead?: boolean;
  /** It neither leads nor works for the one that does. */
  isAlone?: boolean;
  isOpen: boolean;
  onOpen: (id: string) => void;
}

export const isAsleep = ({ state }: DeskLook) => state === 'unclear' || state === 'halted' || state === 'absent';

/** One desk. While times are played, most of them stay as they are. */
export const DeskBox = memo(
  function DeskBox({ desk, question, look, words, name, nick, doing, sender, age, tint, isLead = false, isAlone = false, isOpen, onOpen }: Props) {
    const { t } = useI18n();
    const id = useId();
    const { items, need, spell, state } = look;
    const kind = [words.kind(desk), age].filter(Boolean).join(' · ');
    return (
      <article className="desk" data-desk={desk.id} data-lead={isLead || undefined} data-alone={isAlone || undefined} data-need={need !== null || undefined} data-absent={state === 'absent' || undefined} style={{ '--desk-tint': tint } as CSSProperties}>
        <DeskNick nick={nick} id={`${id}nick`} className="desk__nick" />
        <span className="desk__face">
          <Face agent={desk.agent} asleep={isAsleep(look)} />
          {need !== null && <b className="desk-number">{need}</b>}
        </span>
        <div className="desk__top">
          <h3 data-shared={words.isShared(desk) || undefined}>
            <button type="button" aria-haspopup="dialog" aria-expanded={isOpen} aria-describedby={`${id}nick ${id}state ${id}doing`} onClick={() => onOpen(desk.id)}>
              <CodeText text={name} inline />
            </button>
          </h3>
          <span id={`${id}state`}>
            <StateTag state={state} question={question} />
          </span>
        </div>
        {kind && <p className="desk__kind">{kind}</p>}
        <p className="desk__doing" id={`${id}doing`}>
          <CodeText text={doing} inline />
        </p>
        {(spell?.steps || items.length > 0 || desk.below > 0 || sender) && (
          <div className="desk__facts">
            <Steps steps={spell?.steps ?? null} />
            <Tally items={items} words={words} />
            {desk.below > 0 && <span>{t('desks.below', { count: desk.below })}</span>}
            {sender && <span>{t('desks.sent_by', { name: sender })}</span>}
          </div>
        )}
      </article>
    );
  },
  (old, next) => {
    // Functions are new every time, and what they say depends on the rest.
    const plain = ({ desk, words, onOpen: _, ...rest }: Props) => ({ ...rest, language: words.language, kind: words.kind(desk) });
    return old.desk === next.desk && sameContent(plain(old), plain(next));
  },
);
