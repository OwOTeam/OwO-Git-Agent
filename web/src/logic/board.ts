import { useEffect, useRef, useState } from 'react';
import { api } from '../api/client';
import type { Board, Card, CardSource, Hit, Project, Stage } from '../api/types';
import { useI18n, type Translate } from '../i18n';
import { useResource } from '../lib/useResource';
import { useAction, useShell } from './shell';
import { useTalkSources } from './talkSources';

/** The columns. `dropped` is not one of them: those cards are folded away. */
export const STAGES = ['idea', 'planned', 'doing', 'done'] as const;

/** Finished work piles up. More than this is shown on request. */
const FIRST_CARDS = 12;

type Words = Pick<Card, 'title' | 'note' | 'stage'>;

/** What was started, what is left and what was only mentioned in a project. */
export function useBoard(project: Project) {
  const { t, language } = useI18n();
  const { assist, fail, notify } = useShell();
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
  const scan = (above?: boolean) => change('scan', () => api.post<Board>(`${base}/scan`, { above: above ?? null }));
  // Reading is cheap after the first time: only files that changed are read.
  // Another answer about whose conversations may be read counts at once.
  const allowed = sources.read.join();
  useEffect(() => {
    void scan();
  }, [allowed]);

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

  const put = (card: Card, { title, note, stage }: Words) =>
    api.put<Board>(`${base}/cards/${card.id}`, { title, note, stage });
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
  const save = async (card: Card, words: Words) => {
    const done = await change('save', () => put(card, words));
    if (done && words.stage === 'dropped' && card.stage !== 'dropped') {
      notify({ tone: 'ok', title: t('board.dropped', { title: card.title }), action: undo(() => put(card, card)) });
    }
    return done;
  };
  const remove = async (card: Card) => {
    if (!(await change('remove', () => api.remove<Board>(`${base}/cards/${card.id}`)))) return;
    open(null);
    const { title, note, stage } = card;
    notify({
      tone: 'ok',
      title: t('board.removed', { title }),
      action: undo(() => api.post<Board>(`${base}/cards`, { title, note, stage })),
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
    const cards = board?.cards.filter((card) => card.stage === stage) ?? [];
    const visible = all.includes(stage) ? cards : cards.slice(0, FIRST_CARDS);
    return { stage, cards: visible, count: cards.length, showAll: () => setAll([...all, stage]) };
  };
  return {
    saved,
    board,
    columns: STAGES.map(column),
    dropped: column('dropped'),
    busy,
    scan,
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
    move: (id: string, stage: Stage) => {
      const card = board?.cards.find((item) => item.id === id);
      if (card && card.stage !== stage) void save(card, { ...card, stage });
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
  const [draft, setDraft] = useState<Words>({ title: card.title, note: card.note, stage: card.stage });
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

export const AGENTS = { claude: 'Claude', codex: 'Codex' } as const;

/** The quiet line below a title: where the card comes from and what is left. */
export function describeCard(card: Card, t: Translate): string {
  if (card.open_steps.length) return t('board.steps_left', { count: card.open_steps.length });
  if (card.origin === 'manual') return t('board.by_manual');
  // Conversations explain themselves; leftovers say who left them.
  if (card.origin === 'leftover' && card.reason) return t(`board.reason_${card.reason}`);
  return [...new Set(card.sources.map((source) => AGENTS[source.agent]))].join(', ');
}

/** What the user marked as resting or waiting. */
export function cardMark(card: Card): 'waiting' | 'paused' | null {
  const open = card.stage === 'doing' || card.stage === 'planned';
  return open && (card.reason === 'waiting' || card.reason === 'paused') ? card.reason : null;
}
