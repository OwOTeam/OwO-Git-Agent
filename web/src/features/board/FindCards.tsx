import { Check, Search, SearchX, X } from 'lucide-react';
import { useId, useState, type KeyboardEvent } from 'react';
import type { BoardRule } from '../../api/types';
import { useI18n, type Translate } from '../../i18n';
import { STATES, type Condition, type State } from '../../lib/boardSearch';
import { GROUPINGS, type Grouping } from '../../lib/cardGroups';
import { STAGES, type Place } from '../../lib/places';
import { shortcut } from '../../lib/platform';
import { AGENT_NAMES } from '../../logic/agents';
import type { BoardState } from '../../logic/board';
import { placeName } from '../../logic/cardWords';
import { useKit } from '../../parts/kit';
import { Unfold } from '../../parts/Unfold';
import { FoundInTrash } from './Trash';
import './board.css';

const PLACES: string[] = ['unsorted', ...STAGES, 'archived', 'dropped'];

/** A condition in the words of the interface. What was typed freely stays as it is. */
function nameOf({ kind, value }: Condition, t: Translate): string {
  if (kind === 'stage' && PLACES.includes(value)) return placeName(value as Place, t);
  if (kind === 'state' && STATES.includes(value as State)) return t(`board.state_${value}`);
  if (kind === 'agent' && value in AGENT_NAMES) return AGENT_NAMES[value as keyof typeof AGENT_NAMES];
  return value;
}

/** The one search of the board, and the order of its cards. */
export function FindCards({ state }: { state: BoardState }) {
  const { t } = useI18n();
  const { Button, Empty, IconButton, names } = useKit();
  const { finder, order, board } = state;
  const { conditions, proposals, found, words } = finder;
  const [isListed, setListed] = useState(false);
  const [active, setActive] = useState(-1);
  const list = useId();
  const choose = (condition: Condition) => {
    finder.choose(condition);
    setActive(-1);
    finder.field.current?.focus();
  };
  const onKeys = (event: KeyboardEvent) => {
    if (event.nativeEvent.isComposing) return;
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (step && proposals.length) {
      event.preventDefault();
      setListed(true);
      // -1 is the field itself, before the first and after the last.
      const all = proposals.length + 1;
      setActive(((active + 1 + step + all) % all) - 1);
    } else if (event.key === 'Enter') {
      event.preventDefault();
      const proposal = isListed ? proposals[active] : undefined;
      if (proposal) return choose(proposal);
      finder.settle();
      setListed(false);
    } else if (event.key === 'Escape') {
      // Only what is in the way closes. Then the key belongs to the rest of the page again.
      if (!isListed && !finder.active) return;
      event.preventDefault();
      event.stopPropagation();
      setListed(false);
      setActive(-1);
      finder.clear();
    }
  };
  const isOpen = isListed && proposals.length > 0;
  return (
    <div className="finder" role="search">
      <div className="finder__line">
        <div
          className="finder__field"
          onBlur={(event) => event.currentTarget.contains(event.relatedTarget) || setListed(false)}
        >
          <Search size={16} aria-hidden />
          <input
            ref={finder.field}
            className={names.input}
            role="combobox"
            aria-expanded={isOpen}
            aria-controls={list}
            aria-autocomplete="list"
            aria-activedescendant={isOpen && active >= 0 ? `${list}-${active}` : undefined}
            aria-label={t('board.find')}
            placeholder={t('board.find')}
            title={shortcut('F')}
            autoComplete="off"
            spellCheck={false}
            value={finder.typed}
            onFocus={() => setListed(true)}
            onClick={() => setListed(true)}
            onChange={(event) => {
              finder.setTyped(event.target.value);
              setActive(-1);
              setListed(true);
            }}
            onKeyDown={onKeys}
          />
          {finder.active && <IconButton icon={X} label={t('board.find_clear')} onClick={finder.clear} />}
          <ul id={list} className="finder__list" role="listbox" aria-label={t('board.find_by')} hidden={!isOpen}>
            {proposals.map((proposal, at) => (
              <li
                key={`${proposal.kind}:${proposal.value}`}
                id={`${list}-${at}`}
                role="option"
                aria-selected={at === active}
                // The field keeps the focus, otherwise the list would close first.
                onMouseDown={(event) => event.preventDefault()}
                onClick={() => choose(proposal)}
              >
                <span className={names.muted}>{t(`board.kind_${proposal.kind}`)}</span>
                <span>{nameOf(proposal, t)}</span>
                <span className={names.muted}>{proposal.count}</span>
              </li>
            ))}
          </ul>
        </div>
        <label className="finder__order">
          <span className={names.muted}>{t('board.order')}</span>
          <select className={names.input} value={order.rule} onChange={(event) => order.choose(event.target.value as BoardRule)}>
            {order.rules.map((rule) => (
              <option key={rule} value={rule}>
                {t(`board.order_${rule}`)}
              </option>
            ))}
          </select>
        </label>
        <label className="finder__order">
          <span className={names.muted}>{t('board.group')}</span>
          <select className={names.input} value={order.grouping} onChange={(event) => order.group(event.target.value as Grouping)}>
            {GROUPINGS.map((by) => (
              <option key={by} value={by}>
                {t(`board.group_${by}`)}
              </option>
            ))}
          </select>
        </label>
        {order.rule === 'suggested' && (
          <Button icon={Check} busy={state.busy === 'order'} onClick={() => void order.adopt()}>
            {t('board.order_adopt')}
          </Button>
        )}
      </div>
      <Unfold>
        {(conditions.length > 0 || words.length > 0 || finder.inTalks) && (
          <div className="finder__more">
            {conditions.map((condition) => {
              const label = `${t(`board.kind_${condition.kind}`)}: ${nameOf(condition, t)}`;
              return (
                <button
                  key={`${condition.kind}:${condition.value}`}
                  type="button"
                  className="finder__chip"
                  aria-label={t('board.find_drop', { label })}
                  title={t('board.find_drop', { label })}
                  onClick={() => finder.drop(condition)}
                >
                  <span>{label}</span>
                  <X size={14} aria-hidden />
                </button>
              );
            })}
            {board!.talks > 0 && (words.length > 0 || finder.inTalks) && (
              <label className={names.check}>
                <input type="checkbox" checked={finder.inTalks} onChange={(event) => finder.setInTalks(event.target.checked)} />
                {t('board.find_talks')}
              </label>
            )}
          </div>
        )}
      </Unfold>
      <p className={`finder__count ${names.muted}`} role="status">
        {finder.reading ? t('board.find_reading') : found && t('board.found', { count: found.size, all: board!.cards.length })}
      </p>
      <FoundInTrash state={state} />
      {found?.size === 0 && !finder.reading && (
        <Empty icon={SearchX} title={t('board.find_none')}>
          <p className={names.muted}>{t('board.find_none_text')}</p>
          <div className={names.row}>
            <Button onClick={finder.clear}>{t('board.find_clear')}</Button>
            {words.length > 0 && (
              <Button
                kind="quiet"
                onClick={() => {
                  state.setTyped(finder.typedWords.replaceAll('"', ''));
                  finder.clear();
                  state.capture.current?.focus();
                }}
              >
                {t('board.find_note')}
              </Button>
            )}
          </div>
        </Empty>
      )}
      <p className="card-said" role="status">
        {order.said}
      </p>
    </div>
  );
}
