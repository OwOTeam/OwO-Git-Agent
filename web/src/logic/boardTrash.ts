import { useMemo, useState } from 'react';
import { api } from '../api/client';
import type { Board, Project, Removal, Trashed } from '../api/types';
import { useI18n } from '../i18n';
import type { Changes } from './boardOrder';
import type { Finder } from './boardFinder';
import { useOpenTalk } from './talk';
import { useAction, useShell } from './shell';

const NONE: Trashed[] = [];

/** What a conversation in the trash is called: many never got a title. */
export const trashedName = (item: Trashed) => item.title || item.opening;

/**
 * Conversations that came to nothing. The program only keeps them off the
 * board. Their files go if the user asks for it, after a list of what goes.
 */
export function useBoardTrash(project: Project, { base, board, change, undo }: Changes, finder: Finder) {
  const { t, size } = useI18n();
  const { confirm, notify } = useShell();
  const { run } = useAction();
  const talk = useOpenTalk(project);
  /** Which ones the window shows. `null` while it is closed. */
  const [shown, show] = useState<'all' | 'found' | null>(null);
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

  const put = (talks: string[], back: boolean) => api.put<Board>(`${base}/trash`, { talks, back });
  const putBack = async (talks: string[]) => {
    if (!(await change('trash', () => put(talks, true)))) return;
    notify({
      tone: 'ok',
      title: t('board.trash_put', { count: talks.length }),
      action: undo(() => put(talks, false)),
    });
  };

  const nameOf = (id: string) => {
    const item = all.find((one) => one.talk === id);
    return item ? trashedName(item) : id;
  };
  /** One list for every reason why something stays. */
  const staying = (plan: Removal[]) =>
    (['running', 'wanted', 'changed', 'failed'] as const)
      .map((why) => ({
        title: t(`board.trash_stays_${why}`),
        items: plan.filter((one) => one.refused === why).map((one) => nameOf(one.talk)),
      }))
      .filter(({ items }) => items.length);

  const remove = async (talks: string[]) => {
    let plan: Removal[] = [];
    const looked = await run('trash', async () => {
      plan = await api.post<Removal[]>(`${base}/trash/preview`, { talks });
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
    const agreed = await confirm({
      title: t('board.trash_ask', { count: goes.length }),
      lines: [t('board.trash_forever')],
      groups: [
        {
          title: t('board.trash_goes', { size: size(bytes) }),
          items: goes.map((one) => `${nameOf(one.talk)} · ${size(one.bytes)}`),
        },
        ...stays,
        ...(files.length ? [{ title: t('board.trash_files_stay'), items: files }] : []),
      ],
      confirm: t('board.trash_confirm'),
      danger: true,
    });
    if (!agreed) return false;
    let done: Removal[] = [];
    const seen = goes.map((one) => ({ talk: one.talk, bytes: one.bytes }));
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
    return true;
  };

  return {
    all,
    found,
    /** What the window shows, or `null`. */
    items: shown && (shown === 'found' ? found : all),
    open: show,
    close: () => show(null),
    putBack,
    remove,
    /** Why it is here. */
    cause: (item: Trashed) => {
      const sources = board?.cards.flatMap((card) => card.sources) ?? [];
      const newer = sources.find((source) => source.talk === item.newer)?.title;
      return newer ? t('board.trash_cause_copy_of', { title: newer }) : t(`board.trash_cause_${item.cause}`);
    },
    /** There is nothing to read if only a command was typed. */
    read: (item: Trashed) => talk.read({ ...item, quote: item.opening }),
  };
}

export type BoardTrash = ReturnType<typeof useBoardTrash>;
