import { useMemo } from 'react';
import { ApiError } from '../api/client';
import type { Board, Card, LabelChange, Project, Weight } from '../api/types';
import { useI18n } from '../i18n';
import { MOST_LABELS, readCardLabel, sameLabel, sameLabels } from '../lib/cardLabels';
import { announce } from '../lib/changed';
import { cardNow } from '../lib/numbering';
import type { Changes } from './boardOrder';
import { useShell } from './shell';

/** Labels and importance that the user gives a card. The next reading keeps them. */
export function useCardMarks(project: Project, { cards, board, change, undo }: Changes) {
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

  const put = (card: Card, labels: string[], line: string | null) => cards.put(card, '/labels', { labels, line });
  const preview = (card: Card, labels: string[]) => cards.post<LabelChange>(card, '/labels/preview', { labels });

  /** A word such as "later" stands for a column. The program knows them all, so its answer says which labels stayed. */
  const told = (found: Board, card: Card, labels: string[]) => {
    const kept = cardNow(found, card)?.labels ?? labels;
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
    const onBoard = () => change('labels', async () => told(await put(card, labels, null), card, labels));
    if (!card.file) return onBoard();
    let plan: LabelChange;
    try {
      plan = await preview(card, labels);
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
    // The words of the line name the card, so it has another id then. "Undo" means the same one.
    let now = card;
    const write = async (next: string[], old: string) => {
      const found = await put(now, next, old);
      now = cardNow(found, now) ?? now;
      // The file is changed, which the other views show.
      announce(project.id);
      return found;
    };
    if (!(await change('labels', async () => told(await write(labels, plan.old), card, labels)))) return false;
    const back = async () => write(card.labels, (await preview(now, card.labels)).old);
    notify({ tone: 'ok', title: t('board.labels_written', { file, line }), action: undo(back) });
    return true;
  };

  return {
    known,
    label,
    /** `null` leaves it to the marks in the title again. */
    weigh: (card: Card, weight: Weight | null) =>
      change('weight', () => cards.put(card, '/weight', { weight })),
  };
}
