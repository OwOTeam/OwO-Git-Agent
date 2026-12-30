import { Trash2 } from 'lucide-react';
import { useId } from 'react';
import { WritingField } from '../../features/WritingField';
import type { Card, Project } from '../../api/types';
import { useI18n } from '../../i18n';
import { placesFor, type Place } from '../../lib/places';
import type { BoardState } from '../../logic/board';
import { useCard } from '../../logic/boardCard';
import { cardReason, cardTitle, placeName } from '../../logic/cardWords';
import { CardPlace } from '../../features/board/CardPlace';
import { LabelField, WeightField } from '../../features/board/CardMarks';
import { CardWorkers, hasWorkers } from '../../features/board/CardWorkers';
import { CardTalks } from '../../features/board/CardTalks';
import { Finished } from '../../features/board/Finished';
import { LostCard } from '../../features/board/LostCard';
import { Btn, Field } from '../kit';
import { Window } from '../Window';

/** One card with its words, where it comes from and what is left. */
export function CardPanel({ project, card, state }: { project: Project; card: Card; state: BoardState }) {
  const { t } = useI18n();
  const { draft, change, valid, save, drop, remove, leave, close } = useCard(card, state);
  const form = useId();
  const places = placesFor(card);
  return (
    <Window
      title={card.finished.length ? cardTitle(card, t) : t('board.card')}
      onClose={close}
      footer={
        <>
          <span className="window-aside">
            {card.origin === 'manual' ? (
              <Btn kind="remove" icon={Trash2} busy={state.busy === 'remove'} onClick={remove}>
                {t('board.remove')}
              </Btn>
            ) : card.stage === 'dropped' || !places.includes('dropped') ? (
              <span />
            ) : (
              <Btn kind="remove" onClick={drop}>
                {t('board.drop')}
              </Btn>
            )}
          </span>
          <Btn onClick={close}>{t('common.cancel')}</Btn>
          <Btn type="submit" form={form} kind="primary" busy={state.busy !== null} disabled={!valid}>
            {t('common.save')}
          </Btn>
        </>
      }
    >
      <form
        id={form}
        className="stack card-form"
        onSubmit={(event) => {
          event.preventDefault();
          void save();
        }}
      >
        <LostCard why={state.lost} />
        <div className="card stack">
          {!card.finished.length && (
            <Field label={t('board.card_title')}>
              <input value={draft.title} maxLength={200} onChange={(event) => change({ title: event.target.value })} />
            </Field>
          )}
          <Field label={t('board.card_note')}>
            <WritingField
              rows={3}
              value={draft.note}
              maxLength={4000}
              onChange={(event) => change({ note: event.target.value })}
            />
          </Field>
          <Field label={t('board.card_stage')} hint={cardReason(card, t)}>
            <select value={draft.stage} onChange={(event) => change({ stage: event.target.value as Place })}>
              {places.map((place) => (
                <option key={place} value={place}>
                  {placeName(place, t)}
                </option>
              ))}
            </select>
          </Field>
          {!card.finished.length && (
            <>
              <LabelField labels={draft.labels} known={state.marks.known} onChange={(labels) => change({ labels })} />
              <WeightField card={card} weight={draft.weight} labels={draft.labels} onChange={(weight) => change({ weight })} />
            </>
          )}
        </div>
        {card.finished.length > 0 && (
          <section className="card stack">
            <Finished card={card} />
          </section>
        )}
        <section className="card">
          <h3>{t('board.kept')}</h3>
          <CardPlace card={card} state={state} leave={leave} />
        </section>
        {hasWorkers(card) && (
          <section className="card">
            <h3>{t('board.who')}</h3>
            <CardWorkers project={project} card={card} state={state} leave={leave} />
          </section>
        )}
        {card.open_steps.length > 0 && (
          <section className="card">
            <h3>{t('board.open_steps')}</h3>
            <ul className="bullets">
              {card.open_steps.map((step) => (
                <li key={step}>{step}</li>
              ))}
            </ul>
          </section>
        )}
        {card.sources.length > 0 && (
          <section className="card">
            <h3>{t('board.sources')}</h3>
            <CardTalks project={project} card={card} state={state} leave={leave} />
          </section>
        )}
      </form>
    </Window>
  );
}
