import type { ItemLook, ItemState, SeatState } from '../../lib/desks';
import type { DeskWords } from '../../logic/deskWords';
import { useI18n } from '../../i18n';
import { useKit } from '../../parts/kit';
import type { questionOf } from './questions';
import { DESK_ITEMS, DESKS, outcomeLook } from '../../parts/results';

/** More of them are only counted. */
const MARKS = 8;

interface StateProps {
  state: SeatState;
  question?: ReturnType<typeof questionOf>;
  /** Where many stand side by side, and the whole is told elsewhere. */
  short?: boolean;
}

export function StateTag({ state, question, short }: StateProps) {
  const { t } = useI18n();
  const { Tag } = useKit();
  if (question) {
    const waits = question === 'confirmed';
    const [sure, maybe] = short ? ['desks.state_your_turn', 'switcher.unconfirmed'] : ['talks.how_question', 'desks.maybe_question'];
    return <Tag {...outcomeLook('question', waits)}>{t(waits ? sure : maybe)}</Tag>;
  }
  const { icon, tone } = DESKS[state];
  return (
    <Tag tone={tone} icon={icon}>
      {t(`desks.state_${state}`)}
    </Tag>
  );
}

export function ItemMark({ state }: { state: ItemState }) {
  const { icon: Icon, tone } = DESK_ITEMS[state];
  return (
    <span className="desk-mark" data-tone={tone}>
      <Icon size={13} strokeWidth={2.6} aria-hidden />
    </span>
  );
}

/** One mark for each thing beside a desk, and the same as numbers. One failure does not hide what went well. */
export function Tally({ items, words }: { items: ItemLook[]; words: DeskWords }) {
  if (!items.length) return null;
  const rest = items.length - MARKS;
  return (
    <span className="desk-tally">
      <span className="desk-marks" aria-hidden>
        {items.slice(-MARKS).map(({ item, state }) => (
          <ItemMark key={item.id} state={state} />
        ))}
        {rest > 0 && <span>+{rest}</span>}
      </span>
      <span>{words.tally(items)}</span>
    </span>
  );
}

/** Steps of its own list. There is no bar without a list, and no part of a step. */
export function Steps({ steps }: { steps: [number, number] | null }) {
  const { t } = useI18n();
  if (!steps) return null;
  const [done, all] = steps;
  return (
    <span className="desk-steps">
      <progress value={done} max={all} aria-hidden />
      <span>{t('desks.steps', { done, count: all })}</span>
    </span>
  );
}
