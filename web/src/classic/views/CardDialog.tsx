import { MessageSquare, Trash2 } from 'lucide-react';
import { CodeText } from '../../features/code';
import { WritingField } from '../../features/WritingField';
import type { Card, Project } from '../../api/types';
import { useI18n } from '../../i18n';
import { placesFor, type Place } from '../../lib/places';
import { useCard, type BoardState } from '../../logic/board';
import { cardReason, cardTitle, placeName, sourceName } from '../../logic/cardWords';
import { useOpenTalk } from '../../logic/talk';
import { CardPlace } from '../../features/board/CardPlace';
import { LabelField, WeightField } from '../../features/board/CardMarks';
import { CardWorkers, hasWorkers } from '../../features/board/CardWorkers';
import { SeeWork } from '../../features/board/SeeWork';
import { Finished } from '../../features/board/Finished';
import { LostCard } from '../../features/board/LostCard';
import { Button, Dialog, Field } from '../components/ui';

/** One card with its words, where it comes from and what is left. */
export function CardDialog({ project, card, state }: { project: Project; card: Card; state: BoardState }) {
  const talk = useOpenTalk(project);
  const { t, dateTime } = useI18n();
  const { draft, change, valid, save, drop, remove, leave, close } = useCard(card, state);
  const places = placesFor(card);
  return (
    <Dialog
      title={card.finished.length ? cardTitle(card, t) : t('board.card')}
      onClose={close}
      footer={
        <>
          {card.origin === 'manual' ? (
            <Button
              tone="remove"
              icon={Trash2}
              className="push-left"
              busy={state.busy === 'remove'}
              onClick={remove}
            >
              {t('board.remove')}
            </Button>
          ) : (
            card.stage !== 'dropped' &&
            places.includes('dropped') && (
              <Button tone="quiet" className="push-left" onClick={drop}>
                {t('board.drop')}
              </Button>
            )
          )}
          <Button onClick={close}>{t('common.cancel')}</Button>
          <Button tone="primary" busy={state.busy !== null} disabled={!valid} onClick={save}>
            {t('common.save')}
          </Button>
        </>
      }
    >
      <LostCard why={state.lost} />
      {!card.finished.length && (
        <Field label={t('board.card_title')}>
          <input className="input" value={draft.title} maxLength={200} onChange={(event) => change({ title: event.target.value })} />
        </Field>
      )}
      <Field label={t('board.card_note')}>
        <WritingField
          className="input"
          rows={3}
          value={draft.note}
          maxLength={4000}
          onChange={(event) => change({ note: event.target.value })}
        />
      </Field>
      <Field label={t('board.card_stage')} hint={cardReason(card, t)}>
        <select className="input" value={draft.stage} onChange={(event) => change({ stage: event.target.value as Place })}>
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
      {card.finished.length > 0 && (
        <section className="stack board__part">
          <Finished card={card} />
        </section>
      )}
      <section className="stack board__part">
        <h3>{t('board.kept')}</h3>
        <CardPlace card={card} state={state} leave={leave} />
      </section>
      {hasWorkers(card) && (
        <section className="stack board__part">
          <h3>{t('board.who')}</h3>
          <CardWorkers project={project} card={card} state={state} leave={leave} />
        </section>
      )}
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
                  <strong><CodeText text={source.title || t('board.untitled')} inline /></strong>
                  <span className="muted">
                    {sourceName(card, source, t)} · {dateTime(source.at)}
                  </span>
                  <p className="prose"><CodeText text={source.quote} /></p>
                </div>
                <span className="inline">
                  <SeeWork state={state} agent={source.agent} talk={source.talk} leave={leave} />
                  <Button icon={MessageSquare} onClick={() => void talk.open(source)}>
                    {t('talk.go_on')}
                  </Button>
                </span>
              </li>
            ))}
          </ul>
        </section>
      )}
    </Dialog>
  );
}
