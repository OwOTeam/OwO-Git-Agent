import { FileText, GitBranch, NotebookPen } from 'lucide-react';
import { useI18n } from '../../i18n';
import { isHelper } from '../../lib/actors';
import { keyOf } from '../../lib/bonds';
import { KINDS, type Shared } from '../../lib/shared';
import type { BoardState } from '../../logic/board';
import { cardTitle } from '../../logic/cardWords';
import type { MapState } from '../../logic/talkMap';
import { useKit } from '../../parts/kit';
import { TalkBox } from './TalkBox';

const ICONS = { card: NotebookPen, branch: GitBranch, file: FileText };

/** The conversations on the left, and what connects them on the right: tasks, branches and files. */
export function SharedMap({ state, map }: { state: BoardState; map: MapState }) {
  const { t } = useI18n();
  const { names } = useKit();
  const { shared, unshown, talks } = map;
  const known = new Set(shared.flatMap((one) => one.talks));
  const conversations = talks.actors.filter((actor) => !isHelper(actor));
  const connected = conversations.filter((actor) => known.has(keyOf(actor)));
  if (!shared.length) return <p className={names.muted}>{t('talks.shared_none')}</p>;
  return (
    <div className="talk-shared">
      <ul className="talk-shared__list" aria-label={t('talks.part_talks')}>
        {connected.map((actor) => (
          <li key={keyOf(actor)}>
            <TalkBox actor={actor} map={map} />
          </li>
        ))}
        {conversations.length > connected.length && (
          <li className={names.muted}>{t('talks.shared_others', { count: conversations.length - connected.length })}</li>
        )}
      </ul>
      <div className="talk-shared__list">
        {KINDS.map((kind) => {
          const things = shared.filter((one) => one.kind === kind);
          return things.length ? (
            <section key={kind} aria-label={t(`talks.shared_${kind}`)}>
              <h2>{t(`talks.shared_${kind}`)}</h2>
              <ul className="talk-shared__list">
                {things.map((thing) => (
                  <SharedThing key={thing.id} thing={thing} state={state} />
                ))}
                {kind === 'file' && unshown > 0 && <li className={names.muted}>{t('talks.shared_more', { count: unshown })}</li>}
              </ul>
            </section>
          ) : null;
        })}
      </div>
    </div>
  );
}

function SharedThing({ thing: { kind, id, talks, clashing }, state }: { thing: Shared; state: BoardState }) {
  const { t } = useI18n();
  const { names } = useKit();
  const Icon = ICONS[kind];
  const card = kind === 'card' && state.board?.cards.find((one) => one.id === id);
  return (
    <li className="shared-thing" data-box={`${kind} ${id}`} data-clash={clashing.length > 0 || undefined}>
      <Icon size={16} aria-hidden />
      <span>
        {card ? (
          <button type="button" className="actor__name" onClick={() => state.open(id)}>
            {cardTitle(card, t)}
          </button>
        ) : (
          <span className={names.mono}>{id}</span>
        )}
        <span className={names.muted}>{t('talks.shared_count', { count: talks.length })}</span>
        {clashing.length > 0 && <span className="shared-thing__clash">{t('talks.clash')}</span>}
      </span>
    </li>
  );
}
