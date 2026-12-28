import { ArrowDown, PencilLine, Settings, Square } from 'lucide-react';
import { WritingField } from '../WritingField';
import type { Card, NamingCost, Project } from '../../api/types';
import { useI18n } from '../../i18n';
import type { BoardState } from '../../logic/board';
import { MOST_NAMES, useNaming, type Naming, type Proposal } from '../../logic/cardNames';
import { useShell } from '../../logic/shell';
import { useKit } from '../../parts/kit';
import { Tick } from '../../parts/Tick';
import './board.css';

/** The way to titles by a model. Without conversations, there is nothing to name. */
export function NamingButton({ project, state }: { project: Project; state: BoardState }) {
  const { t } = useI18n();
  const { Button } = useKit();
  const { cards, isOpen, open } = state.names;
  if (!cards.length) return null;
  return (
    <>
      <Button kind="quiet" icon={PencilLine} disabled={state.busy === 'scan'} onClick={open}>
        {t('board.names')}
      </Button>
      {isOpen && <NamingWindow project={project} state={state} />}
    </>
  );
}

function NamingWindow({ project, state }: { project: Project; state: BoardState }) {
  const { t } = useI18n();
  const { Button, Empty, Loading, Window } = useKit();
  const { openSettings } = useShell();
  const { cards, close, take } = state.names;
  const naming = useNaming(project, cards);
  const { proposals, wanted, asking } = naming;
  const compare = (
    <>
      <Button onClick={naming.back}>{t('common.back')}</Button>
      {proposals && proposals.length > 0 && (
        <Button
          kind="primary"
          busy={state.busy === 'names'}
          disabled={!wanted.length}
          onClick={() => void take(wanted).then((done) => done && close())}
        >
          {t('board.names_take', { count: wanted.length })}
        </Button>
      )}
    </>
  );
  const choose = (
    <>
      <Button kind="quiet" icon={Settings} disabled={asking} onClick={() => openSettings('models')}>
        {t('board.names_model')}
      </Button>
      {asking ? (
        <Button kind="caution" icon={Square} onClick={naming.stop}>
          {t('assistant.stop')}
        </Button>
      ) : (
        <Button kind="primary" disabled={!naming.fits || !naming.cost.data} onClick={() => void naming.ask()}>
          {t('board.names_ask', { count: naming.chosen.length })}
        </Button>
      )}
    </>
  );
  return (
    // What a model wrote may have cost something, so a click beside it must not throw it away.
    <Window title={t('board.names')} wide stays={asking || proposals !== null} onClose={close} footer={proposals ? compare : choose}>
      {!proposals ? (
        <Choose naming={naming} cards={cards} />
      ) : proposals.length === 0 ? (
        <Empty icon={PencilLine} title={t('board.names_none')} />
      ) : (
        <>
          <p>{t('board.names_compare')}</p>
          <ul className="card-picks" aria-label={t('board.names_new')}>
            {proposals.map((proposal) => (
              <Compare key={proposal.card.id} proposal={proposal} naming={naming} />
            ))}
          </ul>
        </>
      )}
      {asking && <Loading label={t('board.names_asking')} />}
    </Window>
  );
}

function Choose({ naming, cards }: { naming: Naming; cards: Card[] }) {
  const { t } = useI18n();
  const { Problem, Tag, names } = useKit();
  const { chosen, cost, asking } = naming;
  const most = Math.min(cards.length, MOST_NAMES);
  return (
    <>
      <p>{t('board.names_text')}</p>
      <div className="naming-cost" role="status">
        {chosen.length > MOST_NAMES ? (
          <p>{t('board.names_most', { count: MOST_NAMES })}</p>
        ) : cost.error ? (
          <Problem error={cost.error} onRetry={cost.reload} />
        ) : cost.data ? (
          <Cost cost={cost.data} />
        ) : (
          <p className={names.muted}>{t(chosen.length ? 'board.names_counting' : 'board.names_pick')}</p>
        )}
      </div>
      <label className={names.check}>
        <Tick
          type="checkbox"
          busy={asking}
          checked={chosen.length >= most}
          ref={(field) => {
            if (field) field.indeterminate = chosen.length > 0 && chosen.length < most;
          }}
          onChange={(event) => naming.pickAll(event.target.checked)}
        />
        {cards.length > MOST_NAMES ? t('board.names_first', { count: MOST_NAMES }) : t('board.names_all', { count: cards.length })}
      </label>
      <ul className="card-picks" aria-label={t('board.names_cards')}>
        {cards.map((card) => (
          <li key={card.id}>
            <label className={names.check}>
              <Tick
                type="checkbox"
                busy={asking}
                checked={chosen.includes(card.id)}
                onChange={(event) => naming.toggle(card.id, event.target.checked)}
              />
              <span className="card-picks__text">
                <strong>{card.title}</strong>
                {card.note && <span className={names.muted}>{card.note}</span>}
              </span>
            </label>
            {card.renamed && <Tag>{t('board.names_changed')}</Tag>}
          </li>
        ))}
      </ul>
    </>
  );
}

/** Before anything is sent: what, to whom, and for about how much. */
function Cost({ cost }: { cost: NamingCost }) {
  const { t, money, number } = useI18n();
  const { model, provider } = cost;
  const price = cost.plan
    ? t('board.names_in_plan')
    : cost.cost === null
      ? t('board.names_no_price')
      : t('board.names_price', { cost: money(cost.cost) });
  return (
    <>
      <p>
        {cost.local
          ? t('board.names_local', { model })
          : t('board.names_cloud', { model, provider, count: cost.cards, characters: number(cost.characters) })}
      </p>
      {!cost.local && <p>{price}</p>}
    </>
  );
}

function Compare({ proposal, naming }: { proposal: Proposal; naming: Naming }) {
  const { t } = useI18n();
  const { names } = useKit();
  const { card, title, note, wanted } = proposal;
  return (
    <li>
      <label className={names.check}>
        <input
          type="checkbox"
          checked={wanted}
          aria-label={t('board.names_use', { title: card.title })}
          onChange={(event) => naming.change(card.id, { wanted: event.target.checked })}
        />
        <span className={`card-picks__text ${names.muted}`}>
          <span>{card.title}</span>
          {card.note && <span>{card.note}</span>}
        </span>
      </label>
      <div className="naming-new" data-off={wanted ? undefined : ''}>
        <ArrowDown size={16} aria-hidden />
        <input
          className={names.input}
          value={title}
          maxLength={200}
          disabled={!wanted}
          aria-label={`${t('board.names_title')}: ${card.title}`}
          onChange={(event) => naming.change(card.id, { title: event.target.value })}
        />
        <WritingField
          className={names.input}
          value={note}
          rows={2}
          maxLength={4000}
          disabled={!wanted}
          aria-label={`${t('board.names_note')}: ${card.title}`}
          placeholder={t('board.names_note')}
          onChange={(event) => naming.change(card.id, { note: event.target.value })}
        />
      </div>
    </li>
  );
}
