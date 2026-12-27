import { CodeText } from '../code';
import type { Desk, DeskPage } from '../../api/desks';
import { useI18n } from '../../i18n';
import { eventKey, type DesksState } from '../../logic/desks';
import type { DeskWords } from '../../logic/deskWords';
import { useKit } from '../../parts/kit';
import { EVENT_ICONS } from './events';
import { Said } from './Said';

/** What passed between a desk and the others, the latest first. */
export function Exchange({ desk, page, state, words }: { desk: Desk; page: DeskPage | undefined; state: DesksState; words: DeskWords }) {
  const { t } = useI18n();
  const { Disclose } = useKit();
  const events = state.events.filter(({ from, to }) => from === desk.id || to === desk.id).reverse();
  if (!events.length) return null;
  return (
    <Disclose summary={t(desk.chief ? 'desks.with_chief' : 'desks.with_all', { count: events.length })}>
      <ol className="desk-letters">
        {events.map((event) => {
          const Icon = EVENT_ICONS[event.kind];
          const other = event.from === desk.id ? event.to : event.from;
          // What was handed out has its own words above, and an answer is what was said last.
          const letter = event.kind === 'told' || (event.kind === 'handed_out' && event.from === desk.id) ? page?.letters[event.id] : undefined;
          return (
            <li key={eventKey(event)}>
              <time>{words.time(event.at)}</time>
              <Icon size={14} aria-hidden />
              <div>
                <p>
                  <CodeText text={words.event(event)} inline />
                  {other && ` · ${words.nameOf(other)}`}
                </p>
                {letter && <Said text={letter} />}
              </div>
            </li>
          );
        })}
      </ol>
    </Disclose>
  );
}
