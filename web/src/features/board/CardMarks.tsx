import { Plus, X } from 'lucide-react';
import { useId, useState } from 'react';
import type { Card, Weight } from '../../api/types';
import { useI18n } from '../../i18n';
import { cleanLabel, LABEL_LENGTH, labelsOf, MOST_LABELS, readCardLabel, sameLabel, WEIGHTS } from '../../lib/cardLabels';
import { placeOf } from '../../lib/places';
import type { BoardState } from '../../logic/board';
import { useKit } from '../../parts/kit';
import { Signs } from './CardLabels';
import { LostCard } from './LostCard';
import './board.css';

/** What a field can offer at once without filling the window. */
const MOST_KNOWN = 8;

interface LabelsProps {
  labels: string[];
  /** What the project uses already. */
  known: string[];
  onChange: (labels: string[]) => void;
}

/** Typed ones are added with Enter, a comma, or by leaving the field. */
export function LabelField({ labels, known, onChange }: LabelsProps) {
  const { t } = useI18n();
  const { names } = useKit();
  const [typed, setTyped] = useState('');
  const id = useId();
  const isFull = labels.length >= MOST_LABELS;
  const add = (text: string) => {
    const label = cleanLabel(text);
    setTyped('');
    if (!label || isFull) return;
    // The same one with other exclamation marks takes its place.
    const at = labels.findIndex((other) => sameLabel(other, label));
    onChange(at < 0 ? [...labels, label] : labels.map((other, index) => (index === at ? label : other)));
  };
  const wanted = readCardLabel(typed.trim()).name.toLowerCase();
  const offered = known.filter(
    (name) => name.toLowerCase().includes(wanted) && !labels.some((label) => sameLabel(label, name)),
  );
  return (
    <div className="label-field" role="group" aria-labelledby={id}>
      <strong id={id}>{t('board.labels')}</strong>
      {labels.length > 0 && (
        <ul className="card-labels">
          {labels.map((label) => {
            const { name, weight } = readCardLabel(label);
            return (
              <li key={name} className="label-kept">
                <span className="card-label" data-weight={weight}>
                  <Signs weight={weight} />
                  <span>{name}</span>
                </span>
                <button
                  type="button"
                  aria-label={t('board.label_remove', { label: name })}
                  title={t('board.label_remove', { label: name })}
                  onClick={() => onChange(labels.filter((other) => other !== label))}
                >
                  <X size={14} aria-hidden />
                </button>
              </li>
            );
          })}
        </ul>
      )}
      {isFull ? (
        <p className={names.muted}>{t('board.labels_full', { count: MOST_LABELS })}</p>
      ) : (
        <>
          <input
            className={names.input}
            value={typed}
            maxLength={LABEL_LENGTH + 3}
            aria-label={t('board.label_add')}
            placeholder={t('board.label_add')}
            onChange={(event) => {
              const text = event.target.value;
              if (/[,，]$/.test(text)) add(text.slice(0, -1));
              else setTyped(text);
            }}
            onBlur={() => add(typed)}
            onKeyDown={(event) => {
              // Without a word in the field, Enter saves the card as everywhere else.
              if (event.key !== 'Enter' || !typed.trim() || event.nativeEvent.isComposing) return;
              event.preventDefault();
              add(typed);
            }}
          />
          {offered.length > 0 && (
            <div className="card-labels" role="group" aria-label={t('board.labels_known')}>
              <span className={names.muted}>{t('board.labels_known')}</span>
              {offered.slice(0, MOST_KNOWN).map((name) => (
                <button
                  key={name}
                  type="button"
                  className="card-label"
                  aria-label={t('board.label_take', { label: name })}
                  // Otherwise leaving the field would take what was typed so far, too.
                  onMouseDown={(event) => event.preventDefault()}
                  onClick={() => add('!'.repeat(readCardLabel(typed.trim()).weight) + name)}
                >
                  <Plus size={12} aria-hidden />
                  <span>{name}</span>
                </button>
              ))}
            </div>
          )}
        </>
      )}
    </div>
  );
}

interface WeightProps {
  card: Card;
  /** `null` follows the marks. */
  weight: Weight | null;
  /** What the card will have. */
  labels: string[];
  onChange: (weight: Weight | null) => void;
}

/** How important a card is. Usually its labels say so, but they need not. */
export function WeightField({ card, weight, labels, onChange }: WeightProps) {
  const { t } = useI18n();
  const { Field, names } = useKit();
  // `[!!]` alone belongs to no label.
  const alone = card.own_weight === null ? labelsOf(card).own : 0;
  const said = Math.max(alone, ...labels.map((label) => readCardLabel(label).weight));
  return (
    <Field label={t('board.weight')} hint={weight === null && said > 0 && t('board.weight_said', { signs: '!'.repeat(said) })}>
      <select
        className={names.input}
        value={weight ?? ''}
        onChange={(event) => onChange(event.target.value === '' ? null : (Number(event.target.value) as Weight))}
      >
        <option value="">{t('board.weight_auto')}</option>
        {WEIGHTS.map((one) => (
          <option key={one} value={one}>
            {[t(`board.weight_${one}`), '!'.repeat(one)].filter(Boolean).join('  ')}
          </option>
        ))}
      </select>
    </Field>
  );
}

/** Only the labels and the importance, straight from the menu of a card. */
export function MarkWindow({ card, state }: { card: Card; state: BoardState }) {
  const { t } = useI18n();
  const { Button, Window, names } = useKit();
  const [labels, setLabels] = useState(card.labels);
  const [weight, setWeight] = useState(card.own_weight);
  const close = () => state.mark(null);
  const save = async () => {
    const { title, note } = card;
    if (await state.saveAll(card, { title, note, stage: placeOf(card), labels, weight })) close();
  };
  return (
    <Window
      title={t('board.mark')}
      onClose={close}
      footer={
        <>
          <Button onClick={close}>{t('common.cancel')}</Button>
          <Button
            kind="primary"
            busy={state.busy === 'labels' || state.busy === 'weight'}
            disabled={state.markingLost !== null}
            onClick={() => void save()}
          >
            {t('common.save')}
          </Button>
        </>
      }
    >
      <div className={names.stack}>
        <LostCard why={state.markingLost} />
        <p className={names.muted}>{card.title}</p>
        <LabelField labels={labels} known={state.marks.known} onChange={setLabels} />
        <WeightField card={card} weight={weight} labels={labels} onChange={setWeight} />
      </div>
    </Window>
  );
}
