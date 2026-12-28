import { useMemo, useState } from 'react';
import { api } from '../api/client';
import type { Board, CardSource, Removal, Trashed } from '../api/types';
import { useI18n } from '../i18n';
import type { Changes } from './boardOrder';
import type { Finder } from './boardFinder';
import { useAction, useShell } from './shell';

type Preview = Removal & { protection?: 'open' | 'recent' | 'unknown' | 'archived' | 'task' };
const NONE: Trashed[] = [];
const NO_NEWS: Board['trash_news'] = { talks: [], bytes: 0 };
const NOBODY: CardSource[] = [];

/** What a conversation in the trash is called: many never got a title. */
export const trashedName = (item: Trashed) => item.title || item.opening;

/** What the user put into the trash, and what the rules did. A group without anything is left out. */
export const trashGroups = (items: Trashed[]) =>
  (['user', 'rules'] as const)
    .map((by) => ({ by, items: items.filter((item) => (item.cause === 'moved') === (by === 'user')) }))
    .filter((group) => group.items.length);

/**
 * Conversations that came to nothing, or that the user does not want any more.
 * The program only keeps them off the board. Their files go if the user asks
 * for it, after a list of what goes.
 */
export function useBoardTrash(
  { base, board, change, undo }: Changes,
  finder: Finder,
  read: (source: CardSource) => void,
) {
  const { t, size } = useI18n();
  const { confirm, notify } = useShell();
  const { run } = useAction();
  /** Which ones the window shows, or their ids. `null` while it is closed. */
  const [shown, show] = useState<'all' | 'found' | string[] | null>(null);
  const all = board?.trash ?? NONE;

  const { words, conditions } = finder;
  const found = useMemo(() => {
    // Only what a conversation without a card can have.
    if (!words.length || conditions.some(({ kind }) => kind !== 'agent')) return NONE;
    const fits = (item: Trashed) => {
      const text = `${item.title}\n${item.opening}`.normalize('NFKC').toLowerCase();
      const agents = conditions.map(({ value }) => value.toLowerCase());
      return words.every((word) => text.includes(word)) && (!agents.length || agents.some((agent) => item.agent.startsWith(agent)));
    };
    return all.filter(fits);
  }, [all, words, conditions]);

  const preview = (talks: string[]) => api.post<Preview[]>(`${base}/trash/preview`, { talks });
  const put = (talks: string[], back: boolean) => api.put<Board>(`${base}/trash`, { talks, back });
  const move = (talks: string[]) => api.post<Board>(`${base}/trash/move`, { talks });
  /** Off the board and out of the list. The files stay, and it comes back as it was. */
  const bin = async (talks: string[], title: string): Promise<boolean> => {
    // Protection follows the files, not the last message shown on a card.
    let plan: Preview[] = [];
    const checked = await run('check', async () => {
      plan = await preview(talks);
    }, false);
    if (!checked) return false;
    const why = plan.find((item) => item.protection)?.protection;
    if (why) {
      notify({
        tone: why === 'unknown' ? 'info' : 'attention',
        title,
        text: t(`board.trash_blocked_${why}`),
        action: { label: t('common.try_again'), retry: true, run: () => void bin(talks, title) },
      });
      return false;
    }
    if (!(await change('trash', () => move(talks)))) return false;
    notify({
      tone: 'ok',
      title: t('board.trash_moved', { title }),
      detail: t('board.trash_moved_text'),
      action: undo(() => put(talks, true)),
    });
    return true;
  };
  /** Each one goes back to its own group. */
  const again = async (talks: string[], moved: string[]) => {
    const others = talks.filter((talk) => !moved.includes(talk));
    const after = others.length ? await put(others, false) : null;
    return moved.length ? move(moved) : after!;
  };
  const putBack = async (talks: string[]) => {
    const moved = all.filter((item) => item.cause === 'moved' && talks.includes(item.talk)).map((item) => item.talk);
    if (!(await change('trash', () => put(talks, true)))) return;
    notify({
      tone: 'ok',
      // Only what the rules had taken away could be taken away again.
      title: t(moved.length === talks.length ? 'board.trash_put_moved' : 'board.trash_put', { count: talks.length }),
      action: undo(() => again(talks, moved)),
    });
  };

  const news = board?.trash_news ?? NO_NEWS;
  const returned = board?.returned ?? NOBODY;
  /** The user has heard of these, so the line above the board goes. */
  const told = (talks: string[]) => change('told', () => api.put<Board>(`${base}/trash/told`, { talks }));

  const nameOf = (id: string) => {
    const item = all.find((one) => one.talk === id);
    return item ? trashedName(item) : id;
  };
  /** All files of a conversation go together, so each of them is named by its size. */
  const filesOf = ({ talk, pieces }: Removal) => {
    const files = all.find((one) => one.talk === talk)?.files ?? [];
    return pieces > 1 ? ` · ${t('board.trash_pieces', { count: pieces, sizes: files.map((file) => size(file.bytes)).join(' + ') })}` : '';
  };
  /** One list for every reason why something stays, or a part of it. */
  const staying = (plan: Removal[]) =>
    (['running', 'wanted', 'changed', 'elsewhere', 'failed', 'partly'] as const)
      .map((why) => ({
        title: t(`board.trash_stays_${why}`),
        items: plan.filter((one) => one.refused === why).map((one) => nameOf(one.talk)),
      }))
      .filter(({ items }) => items.length);

  const remove = async (talks: string[]) => {
    let plan: Removal[] = [];
    const looked = await run('trash', async () => {
      plan = await preview(talks);
    });
    if (!looked) return false;
    const goes = plan.filter((one) => !one.refused);
    const stays = staying(plan);
    if (!goes.length) {
      notify({ tone: 'attention', title: t('board.trash_none'), detail: stays.map(({ title }) => title).join(' ') });
      return false;
    }
    const bytes = goes.reduce((sum, one) => sum + one.bytes, 0);
    const files = goes.filter((one) => one.files_stay).map((one) => nameOf(one.talk));
    const losing = new Map(goes.flatMap((one) => one.beginning_of).map(({ talk, title }) => [talk, title]));
    const agreed = await confirm({
      title: t('board.trash_ask', { count: goes.length }),
      lines: [t('board.trash_forever')],
      groups: [
        {
          title: t('board.trash_goes', { size: size(bytes) }),
          items: goes.map((one) => `${nameOf(one.talk)} · ${size(one.bytes)}${filesOf(one)}`),
        },
        ...(losing.size ? [{ title: t('board.trash_beginning_of'), items: [...losing.values()] }] : []),
        ...stays,
        ...(files.length ? [{ title: t('board.trash_files_stay'), items: files }] : []),
      ],
      confirm: t('board.trash_confirm'),
      danger: true,
    });
    if (!agreed) return false;
    let done: Removal[] = [];
    const seen = goes.map((one) => ({ talk: one.talk, bytes: one.bytes, beginning_of: one.beginning_of.map(({ talk }) => talk) }));
    const sent = await change('trash', async () => {
      const result = await api.post<{ board: Board; talks: Removal[] }>(`${base}/trash/delete`, { talks: seen });
      done = result.talks;
      return result.board;
    });
    if (!sent) return false;
    const gone = done.filter((one) => !one.refused);
    const left = staying(done);
    if (gone.length) {
      const freed = gone.reduce((sum, one) => sum + one.bytes, 0);
      notify({ tone: 'ok', title: t('board.trash_deleted', { count: gone.length, size: size(freed) }) });
    }
    if (left.length) {
      const detail = left.map(({ title, items }) => `${title}: ${items.join(', ')}`).join('\n');
      notify({ tone: 'attention', title: t('board.trash_left'), detail });
    }
    const before = done.filter((one) => one.refused === 'gone').map((one) => nameOf(one.talk));
    if (before.length) notify({ tone: 'info', title: t('board.trash_gone'), detail: before.join(', ') });
    return true;
  };

  const shownItems = Array.isArray(shown) ? all.filter((item) => shown.includes(item.talk)) : shown === 'found' ? found : all;
  /** The one that took its place, to open it where it went its own way. */
  const newerOf = (item: Trashed): CardSource | undefined => {
    const sources = board?.cards.flatMap((card) => card.sources) ?? [];
    return item.newer ? sources.find((source) => source.talk === item.newer) : undefined;
  };
  return {
    all,
    found,
    /** What the program sorted out since the user was told. */
    news,
    look: () => {
      show(news.talks);
      void told(news.talks);
    },
    leave: () => void told(news.talks),
    /** Those of the user that are back, because somebody went on with them. */
    returned,
    seen: () => void told(returned.map(({ talk }) => talk)),
    bin,
    /** What the window shows, or `null`. */
    items: shown && shownItems,
    open: show,
    close: () => show(null),
    putBack,
    remove,
    /** Why it is here. */
    cause: (item: Trashed) => {
      if (item.alone) return t('board.trash_cause_alone');
      const title = newerOf(item)?.title;
      return title && item.cause === 'copy' ? t('board.trash_cause_copy_of', { title }) : t(`board.trash_cause_${item.cause}`);
    },
    /** How large it is, and in how many files. */
    sizes: ({ bytes, files }: Trashed) => (files.length > 1 ? t('board.trash_files', { count: files.length, size: size(bytes) }) : size(bytes)),
    newerOf,
    readNewer: (source: CardSource) => read(source),
    /** There is nothing to read if only a command was typed. */
    read: (item: Trashed) => read({ ...item, quote: item.opening }),
  };
}

export type BoardTrash = ReturnType<typeof useBoardTrash>;
