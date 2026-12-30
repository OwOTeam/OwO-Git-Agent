import { useEffect, useRef, useState } from 'react';
import { api, toApiError } from '../api/client';
import type { Board, Card, Project, Readers, Stage, TaskPlan, TaskWish, WrittenTasks } from '../api/types';
import { useI18n } from '../i18n';
import { announce, useChanged } from '../lib/changed';
import { useResource } from '../lib/useResource';
import type { Changes } from './boardOrder';
import { useRehearsed } from './rehearsed';
import { useSecretCheck } from './secrets';
import { useShell } from './shell';

/** Where the user keeps new tasks of a project. Remembered on this computer. */
interface Choice {
  inFile: boolean;
  path: string | null;
  commit: boolean;
}

const KEY = 'owo-new-tasks:';
/** Nothing goes into the project, and nothing is committed, before the user wants it. */
const FIRST: Choice = { inFile: false, path: null, commit: false };

function remembered(project: Project): Choice {
  try {
    return { ...FIRST, ...JSON.parse(localStorage.getItem(KEY + project.id) ?? '{}') };
  } catch {
    return FIRST;
  }
}

/** Only what the user wrote down here can move. The rest is in a file or a conversation already. */
export const canMove = (card: Card) => card.origin === 'manual' && card.stage !== 'dropped';

const nameOf = (path: string) => path.slice(path.lastIndexOf('/') + 1);

/** What would be written, a moment after the wish has changed. The last answer stays until the next one is here. */
function usePlan(project: Project, wish: TaskWish | null) {
  const key = wish && JSON.stringify(wish);
  const [settled, settle] = useState(key);
  useEffect(() => {
    const timer = setTimeout(() => settle(key), settled === null ? 0 : 250);
    return () => clearTimeout(timer);
  }, [key]);
  const url = `/projects/${project.id}/board/tasks/preview`;
  const found = useResource(key && settled, () => api.post<TaskPlan>(url, JSON.parse(settled!)));
  useChanged(project.id, found.reload);
  const last = useRef<TaskPlan | undefined>(undefined);
  if (!key) last.current = undefined;
  else if (found.data) last.current = found.data;
  return { plan: last.current, fits: key !== null && settled === key && found.data !== undefined, error: found.error, reload: found.reload };
}

/** New tasks and own cards, if they belong into a to-do list of the project. See ADR-0035. */
export function useStoring(project: Project, { base, board, change }: Changes, typed: string, stage: Stage, shown: boolean) {
  const { t, explain } = useI18n();
  const { notify, fail } = useShell();
  const check = useSecretCheck();
  const rehearse = useRehearsed(project);
  const [choice, setChoice] = useState(() => remembered(project));
  const [moving, setMoving] = useState<string[] | null>(null);
  /** Words of the user for the commit. `null` follows the task. */
  const [message, setMessage] = useState<string | null>(null);
  const [committing, setCommitting] = useState(false);

  const choose = (part: Partial<Choice>) => {
    const next = { ...choice, ...part };
    localStorage.setItem(KEY + project.id, JSON.stringify(next));
    setChoice(next);
  };
  const { inFile, path } = choice;
  const title = typed.trim();
  const capture = usePlan(project, shown && inFile ? { path, title, stage } : null);
  // Asked once, because it can mean a question to GitHub.
  const readers = useResource(shown && (inFile || moving) ? project.id : null, () => api.get<Readers>(`/projects/${project.id}/readers`)).data;

  const commit = async (file: string, words: string, others: boolean) => {
    const later = (reason?: string) =>
      notify({
        tone: reason ? 'problem' : 'attention',
        title: t('storing.not_committed', { file }),
        detail: reason,
        action: { label: t('storing.commit'), run: () => void commit(file, words, others) },
        stays: true,
      });
    setCommitting(true);
    try {
      const accepted = await check(project, { before: 'commit_file', path: file });
      const done =
        accepted &&
        (await rehearse({
          plan: { does: 'commit_file', path: file, message: words },
          question: {
            title: t('storing.commit_title', { file }),
            lines: [t('storing.commit_text'), ...(others ? [t('storing.commit_others')] : [])],
            groups: [{ title: t('storing.message'), items: [words] }],
            confirm: t('storing.commit'),
            easy: true,
          },
          act: (headers) => api.post(`${base}/files/commit`, { path: file, message: words, accepted }, headers),
        }));
      if (!done) return later();
      announce(project.id);
      notify({ tone: 'ok', title: t('storing.committed', { file }) });
    } catch (error) {
      later(explain(toApiError(error)));
    } finally {
      setCommitting(false);
    }
  };

  /** Writes, and then commits if the user wants both. What is written stays in any case. */
  const write = async (wish: TaskWish, plan: TaskPlan, count: number, words: string) => {
    let written: WrittenTasks | undefined;
    const done = await change('store', async (): Promise<Board> => {
      written = await api.post<WrittenTasks>(`${base}/tasks`, { ...wish, seen: plan.seen });
      announce(project.id);
      return written.board;
    });
    if (!done || !written) return false;
    const { path: file, branch } = written;
    setMessage(null);
    if (choice.commit && !plan.hinder && plan.lines.length) {
      void commit(file, words, plan.pending.length > 0);
    } else {
      const where = branch ? t('storing.on_branch', { branch }) : undefined;
      notify({ tone: 'ok', title: t('storing.written', { count, file }), detail: where });
    }
    return true;
  };

  const wording = (names: string[], file: string) =>
    names.length === 1
      ? t('storing.message_one', { file: nameOf(file), title: names[0]! })
      : t('storing.message_many', { file: nameOf(file), count: names.length });

  /** A file that does not exist yet is only created where the user wants it. */
  const placeOfPlan = (plan: TaskPlan | undefined) => {
    const place = plan?.places.find((one) => one.path === plan.path);
    return place && (place.exists || path === place.path) ? place : undefined;
  };
  return {
    ...choice,
    choose,
    readers,
    committing,
    message,
    setMessage,
    wording,
    placeOfPlan,
    capture,
    /** The new one is not in the list yet, and it is clear which list that is. */
    ready: !inFile || Boolean(placeOfPlan(capture.plan) && !(capture.fits && capture.plan?.same.length)),
    add: async () => {
      let { plan } = capture;
      if (!capture.fits) {
        // Enter came before the preview of these words, and the old one says nothing about them.
        try {
          plan = await api.post<TaskPlan>(`${base}/tasks/preview`, { path, title, stage });
        } catch (error) {
          fail(error);
          return false;
        }
      }
      const place = placeOfPlan(plan);
      if (!plan || !place) return false;
      const words = message?.trim() || wording([title], place.path);
      const isDone = await write({ path: place.path, title, stage }, plan, 1, words);
      // The list may be another one by now.
      if (!isDone) capture.reload();
      return isDone;
    },
    movable: board?.cards.filter(canMove) ?? [],
    moving,
    move: setMoving,
    write,
  };
}

export type Storing = ReturnType<typeof useStoring>;

/** The window: which cards move, and which of them are in the list already. */
export function useMoving(project: Project, storing: Storing, first: string[]) {
  const [picked, pick] = useState(first);
  const [merged, setMerged] = useState<string[]>([]);
  // The board can change meanwhile.
  const cards = storing.movable.filter((card) => picked.includes(card.id));
  const ids = cards.map((card) => card.id);
  const { path } = storing;
  const preview = usePlan(project, { path, stage: 'idea', cards: ids });
  const { plan } = preview;
  const place = storing.placeOfPlan(plan);
  const same = plan?.same.filter((one) => one.card && ids.includes(one.card)) ?? [];
  const merge = same.flatMap(({ card }) => (card && merged.includes(card) ? [card] : []));
  const going = cards.filter((card) => merge.includes(card.id) || !same.some((one) => one.card === card.id));
  const words = storing.message?.trim() || storing.wording(going.map((card) => card.title), plan?.path ?? '');
  return {
    picked: ids,
    toggle: (id: string, on: boolean) => pick(on ? [...ids, id] : ids.filter((other) => other !== id)),
    preview,
    same,
    merge,
    setMerge: (id: string, on: boolean) => setMerged(on ? [...merged, id] : merged.filter((other) => other !== id)),
    going,
    words,
    ready: Boolean(place && preview.fits && going.length),
    go: async () => {
      if (!plan || !place) return;
      const wish: TaskWish = { path: place.path, stage: 'idea', cards: going.map((card) => card.id), merge };
      if (await storing.write(wish, plan, going.length, words)) storing.move(null);
      else preview.reload();
    },
  };
}
