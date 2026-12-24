import { MessageSquare, Trash2 } from 'lucide-react';
import { useEffect, useId, useRef } from 'react';
import type { Card, Project } from '../../api/types';
import { useI18n } from '../../i18n';
import { AGENTS } from '../../logic/agents';
import { placeName, placesFor, useCard, type BoardState, type Place } from '../../logic/board';
import { useOpenTalk } from '../../logic/talk';
import { CardFile } from '../../features/board/Papers';
import { Btn, Field } from '../kit';

/** One card with its words, where it comes from and what is left. */
export function CardPanel({ project, card, state }: { project: Project; card: Card; state: BoardState }) {
  const talk = useOpenTalk(project);
  const { t, dateTime } = useI18n();
  const { draft, change, valid, save, drop, remove, close } = useCard(card, state);
  const element = useRef<HTMLDialogElement>(null);
  const heading = useId();
  useEffect(() => {
    const dialog = element.current!;
    const before = document.activeElement;
    if (!dialog.open) dialog.showModal();
    dialog.querySelector<HTMLElement>('h2')?.focus();
    return () => {
      dialog.close();
      if (before instanceof HTMLElement) before.focus();
    };
  }, []);
  return (
    <dialog
      ref={element}
      className="alert card-panel glass thick raised"
      aria-labelledby={heading}
      onCancel={(event) => {
        event.preventDefault();
        close();
      }}
    >
      <form
        onSubmit={(event) => {
          event.preventDefault();
          void save();
        }}
      >
        <h2 id={heading} tabIndex={-1}>
          {t('board.card')}
        </h2>
        <div className="card stack">
          <Field label={t('board.card_title')}>
            <input value={draft.title} maxLength={200} onChange={(event) => change({ title: event.target.value })} />
          </Field>
          <Field label={t('board.card_note')}>
            <textarea
              rows={3}
              value={draft.note}
              maxLength={4000}
              onChange={(event) => change({ note: event.target.value })}
            />
          </Field>
          <Field label={t('board.card_stage')} hint={card.reason && t(`board.reason_${card.reason}`)}>
            <select value={draft.stage} onChange={(event) => change({ stage: event.target.value as Place })}>
              {[...placesFor(card), 'dropped' as const].map((place) => (
                <option key={place} value={place}>
                  {placeName(place, t)}
                </option>
              ))}
            </select>
          </Field>
        </div>
        {card.file && (
          <section className="card">
            <h3>{t('board.from_file')}</h3>
            <CardFile card={card} onLeave={close} />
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
            <ul className="list origins">
              {card.sources.map((source) => (
                <li key={source.talk + source.quote}>
                  <div>
                    <strong>{source.title || t('board.untitled')}</strong>
                    <span className="small muted">
                      {AGENTS[source.agent]} · {dateTime(source.at)}
                    </span>
                    <p className="prose">{source.quote}</p>
                  </div>
                  <Btn small icon={MessageSquare} onClick={() => void talk.open(source)}>
                    {t('talk.go_on')}
                  </Btn>
                </li>
              ))}
            </ul>
          </section>
        )}
        <div className="line">
          {card.origin === 'manual' ? (
            <Btn kind="remove" icon={Trash2} busy={state.busy === 'remove'} onClick={remove}>
              {t('board.remove')}
            </Btn>
          ) : card.stage === 'dropped' ? (
            <span />
          ) : (
            <Btn kind="quiet" onClick={drop}>
              {t('board.drop')}
            </Btn>
          )}
          <span className="row">
            <Btn onClick={close}>{t('common.cancel')}</Btn>
            <Btn type="submit" kind="primary" busy={state.busy === 'save'} disabled={!valid}>
              {t('common.save')}
            </Btn>
          </span>
        </div>
      </form>
    </dialog>
  );
}
