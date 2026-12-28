import type { Desk } from '../../api/desks';
import { useI18n } from '../../i18n';
import type { DesksState } from '../../logic/desks';
import type { DeskWords } from '../../logic/deskWords';
import { useKit } from '../../parts/kit';
import { questionOf } from './questions';
import { StateTag } from './Marks';

/** Those without a seat, one line each. */
export function MoreDesks({ desks, state, words }: { desks: Desk[]; state: DesksState; words: DeskWords }) {
  const { t } = useI18n();
  const { Disclose } = useKit();
  if (!desks.length) return null;
  return (
    <Disclose summary={t('desks.more', { count: desks.length })}>
      <ul className="desk-rest">
        {desks.map((desk) => {
          const look = state.look(desk);
          return (
            <li key={desk.id} data-desk-row={desk.id}>
              <button type="button" aria-haspopup="dialog" aria-expanded={state.opened?.id === desk.id} onClick={() => state.open(desk.id)}>
                {words.name(desk)}
              </button>
              <span>{words.now(look.spell, state.at)}</span>
              <StateTag state={look.state} question={questionOf(desk, look.spell, state.needs)} />
            </li>
          );
        })}
      </ul>
    </Disclose>
  );
}
