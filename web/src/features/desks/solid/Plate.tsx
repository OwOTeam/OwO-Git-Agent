import type { questionOf } from '../questions';
import { Armchair, Users } from 'lucide-react';
import { memo, useId, useRef, type CSSProperties, type MouseEvent, type PointerEvent } from 'react';
import type { Desk } from '../../../api/desks';
import { useI18n } from '../../../i18n';
import type { DeskLook, SeatState } from '../../../lib/desks';
import type { Nickname } from '../../../lib/nicknames';
import { sameContent } from '../../../lib/useResource';
import type { DeskWords } from '../../../logic/deskWords';
import { DESKS } from '../../../parts/results';
import { DeskNick } from '../DeskNick';
import { StateTag } from '../Marks';
import { onlyShows, unfold } from './fold';

/** A click on any part of a name, and the first tap that only shows the rest of it. */
function useTap(run: () => void) {
  const shows = useRef(false);
  return {
    onPointerDown: ({ currentTarget, pointerType }: PointerEvent) => {
      shows.current = onlyShows(currentTarget, pointerType);
    },
    onClick: ({ currentTarget, detail }: MouseEvent) => {
      // Enter clicks as well, without any finger.
      const isFirst = shows.current && detail > 0;
      shows.current = false;
      if (isFirst) unfold(currentTarget);
      else run();
    },
  };
}

interface Props {
  question: ReturnType<typeof questionOf>;
  desk: Desk;
  look: DeskLook;
  words: DeskWords;
  name: string;
  nick: Nickname;
  doing: string;
  tint: string;
  isOpen: boolean;
  onOpen: (id: string) => void;
}

/**
 * The name of a desk: an ordinary button of the page, and not part of the
 * picture. So Tab, screen readers and large letters work as everywhere. What
 * the picture shows besides, such as the steps, is said here as well. Among
 * many others, only its state is left to see, and without room only the mark
 * of it, or its number if it waits for the user.
 */
export const Plate = memo(
  function Plate({ desk, question, look: { state, need, spell, items }, words, name, nick, doing, tint, isOpen, onOpen }: Props) {
    const { t } = useI18n();
    const id = useId();
    const [done, all] = spell?.steps ?? [0, 0];
    const mark = question === 'unconfirmed' ? 'halted' : question ? 'your_turn' : state;
    const { icon: Icon, tone } = DESKS[mark];
    const tap = useTap(() => onOpen(desk.id));
    return (
      <article
        className="plate"
        data-desk={desk.id}
        data-need={need !== null || undefined}
        data-absent={state === 'absent' || undefined}
        data-open={isOpen || undefined}
        style={{ '--desk-tint': tint } as CSSProperties}
        {...tap}
      >
        {need === null ? (
          <span className="plate__mark desk-mark" data-tone={tone} aria-hidden>
            <Icon size={14} strokeWidth={2.4} />
          </span>
        ) : (
          <b className="desk-number">{need}</b>
        )}
        <div className="plate__top">
          <h3>
            <button type="button" aria-haspopup="dialog" aria-expanded={isOpen} aria-describedby={`${id}nick ${id}state ${id}doing ${id}more`}>
              <span className="plate__name">{name}</span>
            </button>
          </h3>
          <span className="plate__state">
            {/* Read out by its number, also while only the short one is shown. */}
            <span className="plate__full" id={`${id}state`}>
              <StateTag state={state} question={question} />
            </span>
            {question && (
              <span className="plate__short" aria-hidden>
                <StateTag state={state} question={question} short />
              </span>
            )}
          </span>
        </div>
        {/* It stands on the desk in the picture, which cannot be read aloud. */}
        <span className="visually-hidden sr">
          <DeskNick nick={nick} id={`${id}nick`} />
        </span>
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
    const plain = ({ desk: _, words, onOpen: __, ...rest }: Props) => ({ ...rest, language: words.language });
    return old.desk === next.desk && sameContent(plain(old), plain(next));
  },
);

interface SignProps {
  /** `area` and `room` name the same team at different places. */
  sign: string;
  name: string;
  isPressed?: boolean;
  onClick: () => void;
}

/** The sign of an area. A click goes there, and a second one back. */
export function AreaSign({ sign, name, isPressed, onClick }: SignProps) {
  const { t } = useI18n();
  const id = useId();
  return (
    <div className="plate plate--sign" data-sign={sign} {...useTap(onClick)}>
      <Users size={14} aria-hidden />
      <button type="button" title={t('desks.near')} aria-pressed={isPressed} aria-describedby={`${id}near`}>
        <span className="plate__name">{name}</span>
      </button>
      <span className="visually-hidden sr" id={`${id}near`}>
        {t('desks.near')}
      </span>
    </div>
  );
}

const STATES: SeatState[] = ['your_turn', 'failed', 'working', 'in_line', 'unclear', 'halted', 'done', 'absent'];

/** The sign on the door of a team that rests: who, how many, and how they are. A click opens it. */
export function RoomSign({ sign, name, looks, onClick }: Omit<SignProps, 'isPressed'> & { looks: DeskLook[] }) {
  const { t } = useI18n();
  const id = useId();
  const first = Math.min(...looks.map(({ need }) => need ?? Infinity));
  const counts = STATES.map((state) => [state, looks.filter((look) => look.state === state).length] as const).filter(([, count]) => count > 0);
  return (
    <div className="plate plate--sign" data-sign={sign} {...useTap(onClick)}>
      {first < Infinity ? <b className="desk-number">{first}</b> : <Armchair size={14} aria-hidden />}
      <button type="button" title={t('desks.open_area')} aria-describedby={`${id}states ${id}opens`}>
        <span className="plate__name">{name}</span>
      </button>
      <small id={`${id}states`}>
        {t('desks.count_desks', { count: looks.length })}
        <span className="plate__states">{counts.map(([state, count]) => ` · ${t(`desks.state_${state}`)} ${count}`)}</span>
      </small>
      <span className="visually-hidden sr" id={`${id}opens`}>
        {t('desks.open_area')}
      </span>
    </div>
  );
}
