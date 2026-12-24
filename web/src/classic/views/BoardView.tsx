import { Copy, Info, NotebookPen, Plus, RefreshCw, Sparkles, Square, Trash2, TriangleAlert } from 'lucide-react';
import { useState } from 'react';
import type { Card, Project, Stage } from '../../api/types';
import { useI18n } from '../../i18n';
import { AGENTS, STAGES, cardMark, describeCard, useBoard, useCard, type BoardState } from '../../logic/board';
import { Badge, Button, Dialog, Empty, Field, IconButton, Loading, Problem } from '../components/ui';

/** What was started, what is left and what was only mentioned. */
export function BoardView({ project }: { project: Project }) {
  const { t, ago } = useI18n();
  const state = useBoard(project);
  const { saved, board, columns, dropped, busy } = state;
  if (saved.error && !board) return <Problem error={saved.error} onRetry={saved.reload} />;
  if (!board) return <Loading />;
  const reading = busy === 'scan';
  return (
    <div className="board">
      <div className="board__top">
        <Capture state={state} />
        <div className="inline">
          <p className="muted" role="status">
            {reading
              ? t('board.scanning')
              : board.scanned_at && t('board.scanned', { count: board.talks, ago: ago(board.scanned_at) })}
          </p>
          <Button icon={RefreshCw} busy={reading} onClick={() => state.scan()}>
            {t('board.scan')}
          </Button>
          {state.summarizing ? (
            <Button icon={Square} onClick={state.stop}>
              {t('assistant.stop')}
            </Button>
          ) : (
            <Button icon={Sparkles} disabled={reading || board.talks === 0} onClick={state.summarize}>
              {t('board.summarize')}
            </Button>
          )}
        </div>
      </div>
      <div className="board__notes">
        {board.above && (
          <label className="check">
            <input
              type="checkbox"
              checked={board.above.used}
              disabled={reading}
              onChange={(event) => state.scan(event.target.checked)}
            />
            {t('board.above', { folder: board.above.folder, count: board.above.talks })}
          </label>
        )}
        {board.talks > 0 && !board.overview && !state.summarizing && (
          <p className="muted board__hint">{t('board.summarize_hint')}</p>
        )}
        {state.summarizing && <Loading label={t('board.summarizing')} />}
        {board.overview && (
          <section className="callout callout--ai" aria-label={t('board.by_model')}>
            <strong>{t('board.by_model')}</strong>
            <p className="prose">{board.overview.text}</p>
            {board.overview.left_out > 0 && (
              <p className="muted">{t('board.left_out', { count: board.overview.left_out })}</p>
            )}
            <Button busy={busy === 'forget'} onClick={state.forget}>
              {t('board.forget')}
            </Button>
          </section>
        )}
        {board.cards.length === 0 && !reading && (
          <Empty icon={NotebookPen} title={t('board.none')}>
            <p>{t('board.none_text')}</p>
          </Empty>
        )}
      </div>
      <div className="board__columns">
        {columns.map((column) => (
          <Column key={column.stage} column={column} state={state} />
        ))}
      </div>
      {dropped.count > 0 && (
        <details className="more board__dropped">
          <summary>
            {t('board.stage_dropped')} {dropped.count}
          </summary>
          <Cards column={dropped} state={state} />
        </details>
      )}
      {state.card && <CardDialog key={state.card.id} card={state.card} state={state} />}
    </div>
  );
}

function Capture({ state }: { state: BoardState }) {
  const { t, ago } = useI18n();
  return (
    <form
      className="board__capture"
      onSubmit={(event) => {
        event.preventDefault();
        void state.add();
      }}
    >
      <div className="inline">
        <input
          className="input"
          value={state.typed}
          placeholder={t('board.capture')}
          aria-label={t('board.capture')}
          onChange={(event) => state.setTyped(event.target.value)}
        />
        <Button type="submit" tone="primary" icon={Plus} busy={state.busy === 'add'} disabled={!state.typed.trim()}>
          {t('board.add')}
        </Button>
      </div>
      <div role="status">
        {state.hits.length > 0 && (
          <div className="callout board__hits">
            <strong>
              <Info size={16} aria-hidden /> {t('board.hits')}
            </strong>
            <ul>
              {state.hits.map((hit) => (
                <li key={`${hit.card}${hit.at}`}>
                  <span>{hit.card ? hit.title : hit.quote}</span>
                  <span className="muted">
                    {hit.stage
                      ? t('board.hit_card', { stage: t(`board.stage_${hit.stage}`), ago: ago(hit.at) })
                      : t('board.hit_talk', { title: hit.title || t('board.untitled'), ago: ago(hit.at) })}
                  </span>
                </li>
              ))}
            </ul>
          </div>
        )}
      </div>
    </form>
  );
}

type ColumnState = BoardState['dropped'];

function Column({ column, state }: { column: ColumnState; state: BoardState }) {
  const { t } = useI18n();
  const [over, setOver] = useState(false);
  return (
    <section
      className={`board__column ${over ? 'board__column--over' : ''}`}
      aria-label={t(`board.stage_${column.stage}`)}
      onDragOver={(event) => {
        event.preventDefault();
        setOver(true);
      }}
      onDragLeave={(event) => {
        if (!event.currentTarget.contains(event.relatedTarget as Node | null)) setOver(false);
      }}
      onDrop={(event) => {
        event.preventDefault();
        setOver(false);
        state.move(event.dataTransfer.getData('text/plain'), column.stage);
      }}
    >
      <h2>
        {t(`board.stage_${column.stage}`)} <span className="muted">{column.count}</span>
      </h2>
      <Cards column={column} state={state} />
    </section>
  );
}

function Cards({ column, state }: { column: ColumnState; state: BoardState }) {
  const { t } = useI18n();
  if (!column.count) return <p className="muted board__empty">{t('board.empty_stage')}</p>;
  return (
    <>
      <ul className="board__cards">
        {column.cards.map((card) => (
          <CardItem key={card.id} card={card} onOpen={() => state.open(card.id)} />
        ))}
      </ul>
      {column.cards.length < column.count && (
        <Button tone="quiet" onClick={column.showAll}>
          {t('board.show_all', { count: column.count })}
        </Button>
      )}
    </>
  );
}

function CardItem({ card, onOpen }: { card: Card; onOpen: () => void }) {
  const { t, ago, dateTime } = useI18n();
  const mark = cardMark(card);
  return (
    <li draggable onDragStart={(event) => event.dataTransfer.setData('text/plain', card.id)}>
      <button type="button" className="board__card" onClick={onOpen}>
        <span className="board__title">{card.title}</span>
        {card.note && <span className="board__note">{card.note}</span>}
        <span className="muted">
          {describeCard(card, t)} ·{' '}
          <time dateTime={card.updated_at} title={dateTime(card.updated_at)}>
            {ago(card.updated_at)}
          </time>
        </span>
        {card.origin === 'model' && <Badge tone="ai">{t('board.by_model')}</Badge>}
        {mark && <Badge>{t(`board.${mark}`)}</Badge>}
        {card.alike && (
          <span className="board__alike">
            <TriangleAlert size={14} aria-hidden />
            {t('board.alike', { title: card.alike.title, stage: t(`board.stage_${card.alike.stage}`) })}
          </span>
        )}
      </button>
    </li>
  );
}

function CardDialog({ card, state }: { card: Card; state: BoardState }) {
  const { t, dateTime } = useI18n();
  const { draft, change, valid, save, drop, remove, copyCommand, close } = useCard(card, state);
  return (
    <Dialog
      title={t('board.card')}
      onClose={close}
      footer={
        <>
          {card.origin === 'manual' ? (
            <Button
              tone="quiet"
              icon={Trash2}
              className="push-left danger-text"
              busy={state.busy === 'remove'}
              onClick={remove}
            >
              {t('board.remove')}
            </Button>
          ) : (
            card.stage !== 'dropped' && (
              <Button tone="quiet" className="push-left" onClick={drop}>
                {t('board.drop')}
              </Button>
            )
          )}
          <Button onClick={close}>{t('common.cancel')}</Button>
          <Button tone="primary" busy={state.busy === 'save'} disabled={!valid} onClick={save}>
            {t('common.save')}
          </Button>
        </>
      }
    >
      <Field label={t('board.card_title')}>
        <input className="input" value={draft.title} maxLength={200} onChange={(event) => change({ title: event.target.value })} />
      </Field>
      <Field label={t('board.card_note')}>
        <textarea
          className="input"
          rows={3}
          value={draft.note}
          maxLength={4000}
          onChange={(event) => change({ note: event.target.value })}
        />
      </Field>
      <Field label={t('board.card_stage')} hint={card.reason && t(`board.reason_${card.reason}`)}>
        <select className="input" value={draft.stage} onChange={(event) => change({ stage: event.target.value as Stage })}>
          {[...STAGES, 'dropped' as const].map((stage) => (
            <option key={stage} value={stage}>
              {t(`board.stage_${stage}`)}
            </option>
          ))}
        </select>
      </Field>
      {card.open_steps.length > 0 && (
        <section className="stack board__part">
          <h3>{t('board.open_steps')}</h3>
          <ul className="board__steps">
            {card.open_steps.map((step) => (
              <li key={step}>{step}</li>
            ))}
          </ul>
        </section>
      )}
      {card.sources.length > 0 && (
        <section className="stack board__part">
          <h3>{t('board.sources')}</h3>
          <ul className="board__sources">
            {card.sources.map((source) => (
              <li key={source.talk + source.quote}>
                <div>
                  <strong>{source.title || t('board.untitled')}</strong>
                  <span className="muted">
                    {AGENTS[source.agent]} · {dateTime(source.at)}
                  </span>
                  <p className="prose">{source.quote}</p>
                </div>
                <IconButton icon={Copy} label={t('board.resume')} onClick={() => copyCommand(source)} />
              </li>
            ))}
          </ul>
        </section>
      )}
    </Dialog>
  );
}
