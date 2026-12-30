import { useEffect, useMemo, useRef, useState } from 'react';
import { api } from '../api/client';
import type { Board, Card, Mention, Project } from '../api/types';
import { useI18n } from '../i18n';
import {
  propose,
  readQuery,
  sameCondition,
  search,
  without,
  withoutLast,
  type Condition,
  wordsOf,
  type Found,
} from '../lib/boardSearch';
import { heldCard, idNow } from '../lib/numbering';
import { hasCommandKey } from '../lib/platform';
import { windowIsOpen } from '../lib/windows';
import { cardLine, cardReason, cardWho } from './cardWords';
import { useShell } from './shell';

const EMPTY: Card[] = [];

/**
 * The one filter of the board. A label that is clicked, a condition from the
 * list and typed words all end up here. Nothing of it is kept: whoever comes
 * back must not think that cards are gone.
 */
export function useFinder(project: Project, board: Board | null | undefined, shown: boolean) {
  const cards = board?.cards ?? EMPTY;
  const { t } = useI18n();
  const { fail } = useShell();
  const field = useRef<HTMLInputElement>(null);
  const [typed, setTyped] = useState('');
  const [chosen, setChosen] = useState<Condition[]>([]);
  /** Also in what was said, which takes a moment. */
  const [inTalks, setInTalks] = useState(false);
  const [mentions, setMentions] = useState<{ words: string; list: Mention[] } | null>(null);

  const query = useMemo(() => {
    const { words, conditions } = readQuery(typed);
    const more = conditions.filter((one) => !chosen.some((other) => sameCondition(one, other)));
    return { words, conditions: [...chosen, ...more] };
  }, [typed, chosen]);
  const [last, remember] = useState<{ card: Card; filter: typeof query } | null>(null);
  const recent = board && last?.filter === query ? heldCard(board, last.card).card : null;
  const words = query.words.join('\n');
  const active = words !== '' || query.conditions.length > 0;

  useEffect(() => {
    if (!shown || !inTalks || !words) return;
    const controller = new AbortController();
    const timer = setTimeout(() => {
      api.get<Mention[]>(`/projects/${project.id}/board/mentions`, { words }, undefined, controller.signal).then(
        (list) => setMentions({ words, list }),
        (error) => {
          if (controller.signal.aborted) return;
          // Without an answer, the search is over, too.
          setMentions({ words, list: [] });
          fail(error);
        },
      );
    }, 400);
    return () => {
      clearTimeout(timer);
      controller.abort();
    };
  }, [project.id, inTalks, words, shown]);
  const answered = inTalks && mentions?.words === words ? mentions.list : null;

  const found = useMemo(() => {
    if (!active) return null;
    const content = new Map(answered?.map(({ card, quote }) => [card, quote]));
    const hits = search(cards, query, { line: (card) => `${cardLine(card, t)}\n${cardWho(card, t)}`, reason: (card) => cardReason(card, t), content });
    return new Map<string, Found>(hits.map((hit) => [hit.card.id, hit]));
  }, [cards, query, active, answered, t]);

  const clear = () => {
    setTyped('');
    setChosen([]);
  };
  const drop = (condition: Condition) => {
    setChosen(chosen.filter((other) => !sameCondition(condition, other)));
    // It may still be in the field.
    setTyped(without(typed, condition));
  };
  // The browser would search the page, where folded cards are missing.
  useEffect(() => {
    const listen = (event: KeyboardEvent) => {
      if (event.key.toLowerCase() !== 'f' || !hasCommandKey(event) || event.shiftKey || event.altKey) return;
      if (!field.current || windowIsOpen()) return;
      event.preventDefault();
      field.current.focus();
      field.current.select();
    };
    window.addEventListener('keydown', listen);
    return () => window.removeEventListener('keydown', listen);
  }, []);

  return {
    field,
    added: (next: Board, inFile: boolean, title: string) => {
      if (!active) return;
      const item = addedCard(cards, next, inFile, title);
      remember(item ? { card: item, filter: query } : null);
    },
    hidden: recent && found && !found.has(recent.id) ? recent : undefined,
    typed,
    setTyped,
    /** As they were typed, for a new card. */
    typedWords: wordsOf(typed),
    words: query.words,
    /** Everything that narrows the search, whether it was typed or chosen. */
    conditions: query.conditions,
    proposals: useMemo(() => propose(cards, typed, query.conditions), [cards, typed, query]),
    choose: (condition: Condition) => {
      setTyped(withoutLast(typed));
      if (!chosen.some((other) => sameCondition(condition, other))) setChosen([...chosen, condition]);
    },
    /** From a label on a card: the same label again takes it away. */
    toggle: (condition: Condition) => {
      if (query.conditions.some((other) => sameCondition(condition, other))) drop(condition);
      else setChosen([...chosen, condition]);
    },
    /** With Enter, typed conditions become small labels like the chosen ones. */
    settle: () => {
      const { conditions } = readQuery(typed);
      if (!conditions.length) return;
      setChosen(query.conditions);
      setTyped(wordsOf(typed));
    },
    drop,
    clear,
    active,
    /** By the id of the card. `null` without a search. */
    found,
    inTalks,
    setInTalks,
    reading: inTalks && words !== '' && !answered,
  };
}

export type Finder = ReturnType<typeof useFinder>;

/** Adding returns the whole board, possibly rescanned with different ids for existing lines. */
export function addedCard(before: Card[], next: Board, inFile: boolean, title: string) {
  const prior = new Set(before.map((card) => idNow(next, card)));
  const added = next.cards.filter((card) => card.origin === (inFile ? 'file' : 'manual') && !prior.has(card.id));
  if (added.length === 1) return added[0];
  const exact = added.filter((card) => card.title === title);
  return exact.length === 1 ? exact[0] : undefined;
}
