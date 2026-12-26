import { Armchair, Users } from 'lucide-react';
import { memo, useId, type CSSProperties } from 'react';
import type { Desk } from '../../../api/desks';
import { useI18n } from '../../../i18n';
import type { DeskLook, SeatState } from '../../../lib/desks';
import { sameContent } from '../../../lib/useResource';
import type { DeskWords } from '../../../logic/deskWords';
import { StateTag } from '../Marks';

interface Props {
  desk: Desk;
  look: DeskLook;
  words: DeskWords;
  name: string;
  doing: string;
  tint: string;
  isOpen: boolean;
  onOpen: (id: string) => void;
  /** It has the focus, but its desk is not in the picture. */
  onLost: () => void;
}

/**
 * The name of a desk: an ordinary button of the page, and not part of the
 * picture. So Tab, screen readers and large letters work as everywhere. What
 * the picture shows besides, such as the steps, is said here as well.
 */
export const Plate = memo(
  function Plate({ desk, look: { state, need, spell, items }, words, name, doing, tint, isOpen, onOpen, onLost }: Props) {
    const { t } = useI18n();
    const id = useId();
    const [done, all] = spell?.steps ?? [0, 0];
    return (
      <article
        className="plate"
        data-desk={desk.id}
        data-need={need !== null || undefined}
        data-absent={state === 'absent' || undefined}
        data-open={isOpen || undefined}
        style={{ '--desk-tint': tint } as CSSProperties}
        onFocus={(event) => event.currentTarget.hasAttribute('data-away') && onLost()}
      >
        {need !== null && <b className="desk-number">{need}</b>}
        <div className="plate__top">
          <h3>
            <button type="button" aria-haspopup="dialog" aria-expanded={isOpen} aria-describedby={`${id}state ${id}doing ${id}more`} onClick={() => onOpen(desk.id)}>
              {name}
            </button>
          </h3>
          <span id={`${id}state`}>
            <StateTag state={state} />
          </span>
        </div>
        <p className="plate__doing" id={`${id}doing`}>
          {doing}
        </p>
        <span className="visually-hidden sr" id={`${id}more`}>
          {[words.kind(desk), all > 0 && t('desks.steps', { done, count: all }), items.length > 0 && words.tally(items)].filter(Boolean).join('. ')}
        </span>
      </article>
    );
  },
  (old, next) => {
    const plain = ({ desk: _, words, onOpen: __, onLost: ___, ...rest }: Props) => ({ ...rest, language: words.language });
    return old.desk === next.desk && sameContent(plain(old), plain(next));
  },
);

interface SignProps {
  /** `area` and `room` name the same team at different places. */
  sign: string;
  name: string;
  /** Behind the name. */
  note?: string;
  isPressed?: boolean;
  onClick: () => void;
}

/** The sign of an area. A click goes there, and a second one back. */
export function AreaSign({ sign, name, note, isPressed, onClick }: SignProps) {
  return (
    <div className="plate plate--sign" data-sign={sign}>
      <Users size={14} aria-hidden />
      <button type="button" aria-pressed={isPressed} onClick={onClick}>
        {name}
      </button>
      {note && <small>{note}</small>}
    </div>
  );
}

const STATES: SeatState[] = ['your_turn', 'failed', 'working', 'in_line', 'unclear', 'halted', 'done', 'absent'];

/** The sign on the door of a team that rests: who, how many, and how they are. A click opens it. */
export function RoomSign({ sign, name, looks, onClick }: Omit<SignProps, 'note' | 'isPressed'> & { looks: DeskLook[] }) {
  const { t } = useI18n();
  const id = useId();
  const first = Math.min(...looks.map(({ need }) => need ?? Infinity));
  const counts = STATES.map((state) => [state, looks.filter((look) => look.state === state).length] as const).filter(([, count]) => count > 0);
  return (
    <div className="plate plate--sign" data-sign={sign}>
      {first < Infinity ? <b className="desk-number">{first}</b> : <Armchair size={14} aria-hidden />}
      <button type="button" title={t('desks.open_area')} aria-describedby={id} onClick={onClick}>
        {name}
      </button>
      <small id={id}>
        {t('desks.count_desks', { count: looks.length })}
        <span className="plate__states">{counts.map(([state, count]) => ` · ${t(`desks.state_${state}`)} ${count}`)}</span>
      </small>
    </div>
  );
}
