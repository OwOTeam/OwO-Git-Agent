import { useEffect, useMemo, useRef, useState, type DragEvent } from 'react';
import { api } from '../api/client';
import type { Board, Card, CardSource, Hit, Project, Stage, Weight } from '../api/types';
import { useI18n } from '../i18n';
import { sameLabels } from '../lib/cardLabels';
import { useTalksChanged } from '../lib/changed';
import type { Beside } from '../lib/dropPlace';
import { cardNow, heldCard } from '../lib/numbering';
import { placeOf, refusalOf, STAGES, type Place } from '../lib/places';
import { useResource } from '../lib/useResource';
import { useFinder } from './boardFinder';
import { useBoardOrder } from './boardOrder';
import { useBoardTrash } from './boardTrash';
import { useCardClaims } from './cardClaims';
import { useCardLines } from './cardLines';
import { useCardMarks } from './cardMarks';
import { useCardNames } from './cardNames';
import { cardRequests, onRefusal, useHeldCard } from './cardRequests';
import { cardTitle, hasOpenBox } from './cardWords';
import { useGuide } from './guide';
import { useAction, useShell } from './shell';
import { useBoardParts, useRunning } from './conversations';
import { useStoring } from './storing';
import { useOpenTalk } from './talk';
import { useTalkSources } from './talkSources';
import { useTaskList } from './taskList';

/** Finished work piles up. More than this is shown on request. */
const FIRST_CARDS = 12;

/** The question comes by itself once. Whoever closes it finds a button on the board. */
let asked = false;

type Words = Pick<Card, 'title' | 'note'> & { stage: Place };
/** What the window of a card changes. */
type Draft = Words & Pick<Card, 'labels'> & { weight: Weight | null };

const NONE: Card[] = [];

/** What was started, what is left and what was only mentioned in a project. */
export function useBoard(project: Project) {
  const { t, language } = useI18n();
  const { assist, fail, notify } = useShell();
  const { busy, run } = useAction();
  const base = `/projects/${project.id}/board`;
  const saved = useResource(project.id, () => api.get<Board>(base));
  /** Every change answers with the whole board. */
  const [latest, setLatest] = useState<Board | null>(null);
  /** The same for what goes on after a change, when the page has not followed yet. */
  const current = useRef<Board | null>(null);
  const [completion, showCompletion] = useState<{
    file: string;
    line: number;
    choose: (action: 'tick' | 'move' | null) => void;
  } | null>(null);
  const [typed, setTyped] = useState('');
  /** Where the next card goes. */
  const [target, setTarget] = useState<Stage>('idea');
  const capture = useRef<HTMLInputElement>(null);
  const sources = useTalkSources();
  const [hits, setHits] = useState<Hit[]>([]);
  const [all, setAll] = useState<Stage[]>([]);
  const [summarizing, setSummarizing] = useState(false);
  const running = useRef<AbortController | null>(null);
  useEffect(() => () => running.current?.abort(), []);

  const board = latest ?? saved.data;
  const opened = useHeldCard(board ?? null);
  const open = opened.hold;
  /** The card whose labels are being changed, without the rest of it. */
  const marked = useHeldCard(board ?? null);
  const cards = cardRequests(project.id);
  const follow = (found: Board) => {
    current.current = found;
    setLatest(found);
  };
  const read = (above?: boolean) => api.post<Board>(`${base}/scan`, { above: above ?? null, files: null });
  const outdated = onRefusal(() => read().then(follow));
  const settle = (action: () => Promise<Board>) => action().then(follow, outdated);
  const change = (name: string, action: () => Promise<Board>) => run(name, () => settle(action));
  const scan = (above?: boolean) => change('scan', () => read(above));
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
    await change('scan', async () => (found = await read()));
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
    return cards.put(card, '', { title, note, stage: unsorted ? 'idea' : stage, unsorted });
  };
  const undo = (action: () => Promise<Board>) => ({
    label: t('common.undo'),
    run: () => void settle(action).catch(fail),
  });

  const finder = useFinder(project, board);
  const { found } = finder;
  const matching = useMemo(() => {
    const cards = board?.cards ?? NONE;
    return found ? cards.filter((card) => found.has(card.id)) : cards;
  }, [board, found]);
  const refused = (error: unknown) => outdated(error).catch((reason: unknown) => void fail(reason));
  const changes = { base, cards, board: board ?? null, change, undo, refused };
  const order = useBoardOrder(project, changes, matching);
  const { shown } = order;
  /** One place up or down with the keyboard. A folded column opens before the card would leave its visible part. */
  const step = (card: Card, by: 1 | -1) => {
    const cards = shown.filter(({ stage, unsorted }) => stage === card.stage && unsorted === card.unsorted);
    const last = cards.findIndex(({ id }) => id === card.id) + by;
    if (last >= FIRST_CARDS && !all.includes(card.stage)) setAll([...all, card.stage]);
    return order.step(card, by);
  };
  const lines = useCardLines(project, changes);
  const { tick } = lines;
  const marks = useCardMarks(changes, lines);
  const names = useCardNames(changes);
  const claims = useCardClaims(project, changes);
  const talk = useOpenTalk(project);
  const parts = useBoardParts(project);
  const taskList = useTaskList(project.id, parts.part === 'desks' || !!board?.cards.some((card) => card.workers.some((one) => one.task)));
  const tasks = useMemo(() => new Map(taskList.data?.map((task) => [task.id, task])), [taskList.data]);
  const runningBehind = useRunning(project, sources.read, parts.part === 'cards');
  const trash = useBoardTrash(changes, finder, talk.read);
  const storing = useStoring(project, changes, typed, target);

  const add = async () => {
    const title = typed.trim();
    if (!title) return;
    const note = () => change('add', () => api.post(`${base}/cards`, { title, note: '', stage: target }));
    if (await (storing.inFile ? storing.add() : note())) {
      setTyped('');
      if (current.current) finder.added(current.current, storing.inFile, title);
    }
  };
  const save = async (card: Card, words: Words) => {
    if (words.stage === 'done' && card.stage !== 'done' && hasOpenBox(card)) {
      const { path: file, line } = card.file!;
      const answer = await new Promise<'tick' | 'move' | null>((choose) => {
        showCompletion({ file, line: line!, choose });
      });
      showCompletion(null);
      if (!answer) return false;
      if (answer === 'tick') {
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
  /** Everything from the window of a card, one after the other. */
  const saveAll = async (card: Card, draft: Draft) => {
    const { title, note, stage } = draft;
    const hasMarks = !sameLabels(draft.labels, card.labels);
    const hasWeight = draft.weight !== card.own_weight;
    const hasWords = title !== card.title || note !== card.note || stage !== placeOf(card);
    // Without a change, the card must not count as one that the user has edited.
    if (hasWords && !(await save(card, { title, note, stage }))) return false;
    // Marks that were typed into the title are labels by now, and stay.
    const now = cardNow(current.current, card) ?? card;
    const typedIn = hasWords ? now.labels.filter((label) => !card.labels.includes(label)) : [];
    if (hasWeight && !(await marks.weigh(now, draft.weight))) return false;
    // Its line is the one that this window has shown, or what was written there.
    return !hasMarks || marks.label({ ...now, line: lines.latest(card.line) }, [...draft.labels, ...typedIn]);
  };
  const remove = async (card: Card) => {
    if (!(await change('remove', () => cards.remove(card)))) return;
    open(null);
    notify({
      tone: 'ok',
      title: t('board.removed', { title: card.title }),
      text: t('board.no_trash'),
      action: undo(() => cards.post(card, '/restore')),
    });
  };
  const summarize = async () => {
    const controller = new AbortController();
    running.current = controller;
    setSummarizing(true);
    try {
      // The model answers with data, so there is nothing to read meanwhile.
      const result = await assist<Board>(project, 'board', { language }, () => {}, controller.signal);
      if (result) follow(result);
    } catch (error) {
      fail(error, () => void summarize());
    } finally {
      running.current = null;
      setSummarizing(false);
    }
  };

  const column = (stage: Stage) => {
    const isHere = (card: Card) => card.stage === stage && !card.unsorted;
    const cards = shown.filter(isHere);
    const visible = all.includes(stage) ? cards : cards.slice(0, FIRST_CARDS);
    return {
      stage,
      cards: visible,
      count: cards.length,
      /** With those that the search leaves out. */
      total: board?.cards.filter(isHere).length ?? 0,
      showAll: () => setAll([...all, stage]),
    };
  };
  const waiting = shown.filter((card) => card.unsorted);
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
    tasks,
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
    unsorted: {
      stage: 'idea' as const,
      cards: waiting,
      count: waiting.length,
      total: board?.cards.filter((card) => card.unsorted).length ?? 0,
      showAll: () => {},
    },
    /** Whether there is anything that could be put back. */
    sortable: board?.cards.some((card) => card.file) ?? false,
    useFile: (path: string, used: boolean) =>
      change('scan', () => api.post<Board>(`${base}/scan`, { above: null, files: { [path]: used } })),
    tick,
    completion,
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
    card: opened.card,
    /** Which window it is, whatever happens to the id of its card. */
    cardKey: opened.key,
    lost: opened.lost,
    open,
    marking: marked.card,
    markingKey: marked.key,
    markingLost: marked.lost,
    mark: marked.hold,
    marks,
    order: { ...order, step },
    finder,
    trash,
    names,
    claims,
    storing,
    /** Its cards, or the conversations behind them. */
    parts,
    /** How much runs in the background behind a card. */
    runningBehind,
    /** Opens the conversation at the words a card is based on. */
    readWords: (source: CardSource) => talk.read(source, { toWords: true }),
    save,
    saveAll,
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
    move: async (id: string, place: Place, beside: Beside | null = null) => {
      // The board can be another one than when it was picked up.
      const picked = held.current?.id === id ? held.current : board?.cards.find((item) => item.id === id);
      release();
      const card = picked && board && heldCard(board, picked).card;
      if (!card) return void notify({ tone: 'info', title: t('board.move_lost') });
      if (refusalOf(card, place)) return;
      if (placeOf(card) !== place && !(await save(card, { ...card, stage: place }))) return;
      const { stage, unsorted } = cardNow(current.current, card) ?? card;
      // Both ids are from the board on which the user let go.
      if (beside && placeOf({ ...card, stage, unsorted }) === place) await order.place({ ...card, stage, unsorted }, beside);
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
  const [draft, setDraft] = useState<Draft>({
    title: card.title,
    note: card.note,
    stage: placeOf(card),
    labels: card.labels,
    weight: card.own_weight,
  });
  const close = () => state.open(null);
  return {
    draft,
    // The label that is being typed is taken when the field is left, together with the click on "Save".
    change: (part: Partial<Draft>) => setDraft((before) => ({ ...before, ...part })),
    valid: draft.title.trim() !== '' && !state.lost,
    save: async () => {
      if (await state.saveAll(card, draft)) close();
    },
    drop: async () => {
      if (await state.saveAll(card, { ...draft, stage: 'dropped' })) close();
    },
    /** Before something else is shown: what was typed is kept. `false` if that did not work. */
    leave: async () => {
      const title = draft.title.trim() ? draft.title : card.title;
      const isSaved = await state.saveAll(card, { ...draft, title });
      if (isSaved) close();
      return isSaved;
    },
    remove: () => state.remove(card),
    close,
  };
}
