import { useMemo } from 'react';
import type { Board, Card, LabelChange, Weight } from '../api/types';
import { useI18n } from '../i18n';
import { MOST_LABELS, readCardLabel, sameLabel, sameLabels } from '../lib/cardLabels';
import { cardNow } from '../lib/numbering';
import type { Changes } from './boardOrder';
import type { useCardLines } from './cardLines';
import { useShell } from './shell';

/** Labels and importance that the user gives a card. The next reading keeps them. */
export function useCardMarks({ cards, board, change, undo, refused }: Changes, lines: ReturnType<typeof useCardLines>) {
  const { t } = useI18n();
  const { ask, notify } = useShell();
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
    const onBoard = () => change('labels', async () => told(await cards.put(card, '/labels', { labels }), card, labels));
    // A plan without a heading has no line for them.
    if (!card.line) return onBoard();
    let plan: LabelChange;
    try {
      plan = await lines.preview(card.line, labels);
    } catch (error) {
      await refused(error);
      return false;
    }
    if (plan.line.text === plan.new) return onBoard();
    const { path: file, line } = plan.line;
    const answer = await ask({
      title: t('board.labels_title'),
      lines: [t('board.labels_text', { file, line })],
      groups: [
        { title: t('board.labels_now'), items: [plan.line.text.trim()] },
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
    // The line that the question showed.
    let now = plan.line;
    const write = async (next: string[]) => {
      const written = await lines.label(now, next);
      now = written.line;
      return written.board;
    };
    if (!(await change('labels', async () => told(await write(labels), card, labels)))) return false;
    notify({ tone: 'ok', title: t('board.labels_written', { file, line }), action: undo(() => write(card.labels)) });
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
