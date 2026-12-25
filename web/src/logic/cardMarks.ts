import { useMemo } from 'react';
import { api, ApiError } from '../api/client';
import type { Board, Card, LabelChange, Project, Weight } from '../api/types';
import { useI18n } from '../i18n';
import { MOST_LABELS, readCardLabel, sameLabel, sameLabels } from '../lib/cardLabels';
import { announce } from '../lib/changed';
import type { Changes } from './boardOrder';
import { useShell } from './shell';

/** Labels and importance that the user gives a card. The next reading keeps them. */
export function useCardMarks(project: Project, { base, board, change, undo }: Changes) {
  const { t } = useI18n();
  const { ask, fail, notify } = useShell();
  /** What the project uses, the most common first. */
  const known = useMemo(() => {
    const names = new Map<string, { name: string; count: number }>();
    for (const label of board?.cards.flatMap((card) => card.labels) ?? []) {
      const { name } = readCardLabel(label);
      const entry = names.get(name.toLowerCase()) ?? { name, count: 0 };
      names.set(name.toLowerCase(), { ...entry, count: entry.count + 1 });
    }
    return [...names.values()].sort((a, b) => b.count - a.count || a.name.localeCompare(b.name)).map(({ name }) => name);
  }, [board]);

  const put = (id: string, labels: string[], line: string | null) =>
    api.put<Board>(`${base}/cards/${id}/labels`, { labels, line });
  const preview = (id: string, labels: string[]) =>
    api.post<LabelChange>(`${base}/cards/${id}/labels/preview`, { labels });
  /** The file is changed then, which the other views show. */
  const write = async (id: string, labels: string[], line: string) => {
    const found = await put(id, labels, line);
    announce(project.id);
    return found;
  };

  /** A word such as "later" stands for a column. The program knows them all, so its answer says which labels stayed. */
  const told = (found: Board, id: string, labels: string[]) => {
    const kept = found.cards.find((card) => card.id === id)?.labels ?? labels;
    const lost = labels.filter((label) => !kept.some((other) => sameLabel(other, label)));
    if (lost.length && kept.length < MOST_LABELS) {
      const words = lost.map((label) => readCardLabel(label).name).join(', ');
      notify({ tone: 'attention', title: t('board.labels_taken', { labels: words }), detail: t('board.labels_taken_hint') });
    } else if (lost.length) {
      notify({ tone: 'attention', title: t('board.labels_full', { count: MOST_LABELS }) });
    }
    return found;
  };

  /** For a card from a file, the user sees what would change there and can keep the file as it is. */
  const label = async (card: Card, labels: string[]): Promise<boolean> => {
    if (sameLabels(labels, card.labels)) return true;
    const onBoard = () => change('labels', async () => told(await put(card.id, labels, null), card.id, labels));
    if (!card.file) return onBoard();
    let plan: LabelChange;
    try {
      plan = await preview(card.id, labels);
    } catch (error) {
      // A plan without a heading has no line for them, or somebody took the line away.
      if (error instanceof ApiError && error.code === 'file_changed') return onBoard();
      fail(error);
      return false;
    }
    if (plan.old === plan.new) return onBoard();
    const { path: file, line } = plan;
    const answer = await ask({
      title: t('board.labels_title'),
      lines: [t('board.labels_text', { file, line })],
      groups: [
        { title: t('board.labels_now'), items: [plan.old.trim()] },
        { title: t('board.labels_then'), items: [plan.new.trim()] },
      ],
      options: ['file', 'board'].map((id) => ({
        id,
        label: t(`board.labels_${id}`),
        hint: t(`board.labels_${id}_hint`),
      })),
      confirm: t('board.labels_confirm'),
    });
    if (!answer) return false;
    if (answer.option === 'board') return onBoard();
    if (!(await change('labels', async () => told(await write(card.id, labels, plan.old), plan.card, labels)))) return false;
    // The words of the line name the card, so it is another one now.
    const back = async () => write(plan.card, card.labels, (await preview(plan.card, card.labels)).old);
    notify({ tone: 'ok', title: t('board.labels_written', { file, line }), action: undo(back) });
    return true;
  };

  return {
    known,
    label,
    /** `null` leaves it to the marks in the title again. */
    weigh: (card: Card, weight: Weight | null) =>
      change('weight', () => api.put<Board>(`${base}/cards/${card.id}/weight`, { weight })),
  };
}
