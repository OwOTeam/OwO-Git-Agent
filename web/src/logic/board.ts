import { useEffect, useRef, useState, type DragEvent } from 'react';
import { api } from '../api/client';
import type { Board, Card, CardSource, Hit, Project, Stage } from '../api/types';
import { useI18n, type Translate } from '../i18n';
import { useResource } from '../lib/useResource';
import { announce, useTalksChanged } from '../lib/changed';
import { placeKey, placeOf, refusalOf, STAGES, type Place } from '../lib/places';
import { AGENTS } from './agents';
import { useGuide } from './guide';
import { useAction, useShell } from './shell';
import { useTalkSources } from './talkSources';

export const placeName = (place: Place, t: Translate) => t(placeKey(place));

/** Finished work piles up. More than this is shown on request. */
const FIRST_CARDS = 12;

/** The question comes by itself once. Whoever closes it finds a button on the board. */
let asked = false;

type Words = Pick<Card, 'title' | 'note'> & { stage: Place };

/** What was started, what is left and what was only mentioned in a project. */
export function useBoard(project: Project) {
  const { t, language } = useI18n();
  const { ask, assist, fail, notify } = useShell();
  const { busy, run } = useAction();
  const base = `/projects/${project.id}/board`;
  const saved = useResource(project.id, () => api.get<Board>(base));
  /** Every change answers with the whole board. */
  const [latest, setLatest] = useState<Board | null>(null);
  const [typed, setTyped] = useState('');
  /** Where the next card goes. */
  const [target, setTarget] = useState<Stage>('idea');
  const capture = useRef<HTMLInputElement>(null);
  const sources = useTalkSources();
  const [hits, setHits] = useState<Hit[]>([]);
  const [opened, open] = useState<string | null>(null);
  const [all, setAll] = useState<Stage[]>([]);
  const [summarizing, setSummarizing] = useState(false);
  const running = useRef<AbortController | null>(null);
  useEffect(() => () => running.current?.abort(), []);

  const board = latest ?? saved.data;
  const change = (name: string, action: () => Promise<Board>) => run(name, async () => setLatest(await action()));
  const scan = (above?: boolean) => change('scan', () => api.post<Board>(`${base}/scan`, { above: above ?? null, files: null }));
  const { unknown, undecided } = sources;
  const { page } = useGuide();
  /** The user has just agreed or refused, and the board follows. */
  const [following, setFollowing] = useState(false);
  const started = useRef(false);
  // Reading is cheap after the first time: only files that changed are read.
  useEffect(() => {
    if (unknown || started.current) return;
    started.current = true;
    if (!undecided) void scan();
  }, [unknown, undecided]);
  // The introduction shows the board, too, and must not be interrupted.
  useEffect(() => {
    if (!undecided || asked || page !== null) return;
    asked = true;
    sources.ask();
  }, [undecided, page]);
  useTalksChanged(async (fromQuestion) => {
    setFollowing(fromQuestion);
    let found: Board | null = null;
    await change('scan', async () => (found = await api.post<Board>(`${base}/scan`, { above: null, files: null })));
    setFollowing(false);
    if (!found || !fromQuestion) return;
    const { talks, cards }: Board = found;
    const done = `${t('sources.done', { count: talks })} · ${t('sources.done_cards', { count: cards.length })}`;
    notify(sources.read.length ? { tone: 'ok', title: done } : { tone: 'info', title: t('sources.refused') });
  });

  useEffect(() => {
    const text = typed.trim();
    if (text.length < 4) {
      setHits([]);
      return;
    }
    let current = true;
    const timer = setTimeout(() => {
      // Only a hint. If it fails, noting the idea still works.
      api.get<Hit[]>(`${base}/lookup`, { text }).then(
        (found) => current && setHits(found),
        () => current && setHits([]),
      );
    }, 300);
    return () => {
      current = false;
      clearTimeout(timer);
    };
  }, [base, typed]);

  const put = (card: Card, { title, note, stage }: Words) => {
    const unsorted = stage === 'unsorted';
    return api.put<Board>(`${base}/cards/${card.id}`, { title, note, stage: unsorted ? 'idea' : stage, unsorted });
  };
  const undo = (action: () => Promise<Board>) => ({
    label: t('common.undo'),
    run: () => void action().then(setLatest).catch(fail),
  });

  const add = async () => {
    const title = typed.trim();
    if (title && (await change('add', () => api.post(`${base}/cards`, { title, note: '', stage: target })))) {
      setTyped('');
    }
  };
  /** Changes one box in a file of the project. The card follows the file. */
  const tick = async (card: Card, ticked: boolean) => {
    const send = (value: boolean) => api.put<Board>(`${base}/cards/${card.id}/tick`, { ticked: value });
    const finish = (found: Board) => {
      // The file is changed now, which the other views show.
      announce(project.id);
      return found;
    };
    if (!(await change('tick', () => send(ticked).then(finish)))) return false;
    notify({
      tone: 'ok',
      title: t('board.ticked', { file: card.file!.path }),
      action: undo(() => send(!ticked).then(finish)),
    });
    return true;
  };
  const save = async (card: Card, words: Words) => {
    if (words.stage === 'done' && card.stage !== 'done' && hasOpenBox(card)) {
      const { path: file, line } = card.file!;
      const answer = await ask({
        title: t('board.tick_title'),
        lines: [t('board.tick_text', { file, line: line! })],
        options: ['tick', 'move'].map((id) => ({ id, label: t(`board.tick_${id}`) })),
        confirm: t('board.tick_confirm'),
      });
      if (!answer) return false;
      if (answer.option === 'tick') {
        const same = words.title === card.title && words.note === card.note;
        return (same || (await change('save', () => put(card, words)))) && tick(card, true);
      }
    }
    const done = await change('save', () => put(card, words));
    // Both are folded up, so the card is gone from sight.
    const gone = words.stage === 'dropped' ? 'board.dropped' : words.stage === 'archived' ? 'board.archived' : null;
    if (done && gone && card.stage !== words.stage) {
      notify({
        tone: 'ok',
        title: t(gone, { title: cardTitle(card, t) }),
        action: undo(() => put(card, { ...card, stage: placeOf(card) })),
      });
    }
    return done;
  };
  const remove = async (card: Card) => {
    if (!(await change('remove', () => api.remove<Board>(`${base}/cards/${card.id}`)))) return;
    open(null);
    const { title, labels, note, stage } = card;
    // Labels can only be given as marks in front of the title.
    const marked = labels.map((label) => `[${label}]`).join('') + ' ' + title;
    const again = { title: marked.length > 200 ? title : marked.trim(), note, stage };
    notify({
      tone: 'ok',
      title: t('board.removed', { title }),
      action: undo(() => api.post<Board>(`${base}/cards`, again)),
    });
  };
  const summarize = async () => {
    const controller = new AbortController();
    running.current = controller;
    setSummarizing(true);
    try {
      // The model answers with data, so there is nothing to read meanwhile.
      const result = await assist<Board>(project, 'board', { language }, () => {}, controller.signal);
      if (result) setLatest(result);
    } catch (error) {
      fail(error, () => void summarize());
    } finally {
      running.current = null;
      setSummarizing(false);
    }
  };

  const column = (stage: Stage) => {
    const cards = board?.cards.filter((card) => card.stage === stage && !card.unsorted) ?? [];
    const visible = all.includes(stage) ? cards : cards.slice(0, FIRST_CARDS);
    return { stage, cards: visible, count: cards.length, showAll: () => setAll([...all, stage]) };
  };
  const waiting = board?.cards.filter((card) => card.unsorted) ?? [];
  /** The card that is being dragged. What is dragged cannot be read before it is dropped. */
  const held = useRef<Card | null>(null);
  const [holding, setHolding] = useState(false);
  const release = () => {
    held.current = null;
    setHolding(false);
  };
  return {
    saved,
    board,
    columns: STAGES.map(column),
    /** What stands in place of the columns until the user has decided. */
    gate: unknown ? ('loading' as const) : undecided ? ('ask' as const) : following ? ('reading' as const) : null,
    dropped: column('dropped'),
    archived: {
      ...column('archived'),
      /** How many of them something happened to. */
      news: board?.cards.filter((card) => card.stage === 'archived' && card.news).length ?? 0,
    },
    /** Plans that say nothing about how far they are, and those that were put back. */
    unsorted: { stage: 'idea' as const, cards: waiting, count: waiting.length, showAll: () => {} },
    /** Whether there is anything that could be put back. */
    sortable: board?.cards.some((card) => card.file) ?? false,
    useFile: (path: string, used: boolean) =>
      change('scan', () => api.post<Board>(`${base}/scan`, { above: null, files: { [path]: used } })),
    tick,
    busy,
    scan,
    /** From the button: asks first if nothing may be read. */
    read: () => (sources.read.length || board?.files.length ? void scan() : sources.ask()),
    canRead: sources.found.length > 0 || Boolean(board?.files.length),
    typed,
    setTyped,
    target,
    setTarget,
    capture,
    /** From the button of a column: the field is ready, with the right column. */
    addTo: (stage: Stage) => {
      setTarget(stage);
      capture.current?.focus();
    },
    sources,
    hits,
    add,
    card: board?.cards.find((card) => card.id === opened),
    open,
    save,
    /** For drag and drop. */
    grab: (event: DragEvent, card: Card) => {
      held.current = card;
      event.dataTransfer.setData('text/plain', card.id);
      // The browser gives up if the page changes while it starts to drag.
      setTimeout(() => setHolding(held.current !== null));
    },
    release,
    /** Whether a card is being dragged. */
    holding,
    held: () => held.current,
    move: (id: string, place: Place) => {
      release();
      const card = board?.cards.find((item) => item.id === id);
      if (card && placeOf(card) !== place && !refusalOf(card, place)) void save(card, { ...card, stage: place });
    },
    remove,
    summarizing,
    summarize,
    stop: () => running.current?.abort(),
    forget: () => change('forget', () => api.remove<Board>(`${base}/summary`)),
  };
}

export type BoardState = ReturnType<typeof useBoard>;

/** One card in the dialog, with changes that are not saved yet. */
export function useCard(card: Card, state: BoardState) {
  const [draft, setDraft] = useState<Words>({ title: card.title, note: card.note, stage: placeOf(card) });
  const close = () => state.open(null);
  return {
    draft,
    change: (part: Partial<Words>) => setDraft({ ...draft, ...part }),
    valid: draft.title.trim() !== '',
    save: async () => {
      if (await state.save(card, draft)) close();
    },
    drop: async () => {
      if (await state.save(card, { ...draft, stage: 'dropped' })) close();
    },
    remove: () => state.remove(card),
    close,
  };
}

/** Continues a conversation in a terminal, in the folder of the project. */
export function resumeCommand({ agent, talk }: CardSource): string {
  return agent === 'claude' ? `claude --resume ${talk}` : `codex resume ${talk}`;
}

/** A card for old ticks has no title of its own, only the name of its file. */
export const cardTitle = (card: Card, t: Translate): string =>
  card.finished.length ? t('board.finished', { count: card.finished.length }) : card.title;

/** The quiet line below a title: where the card comes from and what is left. */
export function describeCard(card: Card, t: Translate): string {
  if (card.finished.length) return card.title;
  if (card.file) {
    const { path, done, all } = card.file;
    const steps = card.open_steps.length;
    const rest = all ? t('board.file_progress', { done, all }) : steps ? t('board.steps_left', { count: steps }) : '';
    return [rest, path.slice(path.lastIndexOf('/') + 1)].filter(Boolean).join(' · ');
  }
  if (card.open_steps.length) return t('board.steps_left', { count: card.open_steps.length });
  if (card.origin === 'manual') return t('board.by_manual');
  // Conversations explain themselves; leftovers say who left them.
  if (card.origin === 'leftover' && card.reason) return t(`board.reason_${card.reason}`);
  return [...new Set(card.sources.map((source) => AGENTS[source.agent]))].join(', ');
}

/** Stands for a box in a file that is not ticked yet. */
export const hasOpenBox = (card: Card) => typeof card.file?.line === 'number' && card.reason !== 'ticked';

/** What the user marked as resting or waiting. */
export function cardMark(card: Card): 'waiting' | 'paused' | null {
  const open = card.stage === 'doing' || card.stage === 'planned';
  return open && (card.reason === 'waiting' || card.reason === 'paused') ? card.reason : null;
}
