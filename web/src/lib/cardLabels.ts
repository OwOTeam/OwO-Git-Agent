import type { Card, Weight } from '../api/types';

/** As many exclamation marks as count. */
export const MOST_IMPORTANT = 3;
export const WEIGHTS: Weight[] = [0, 1, 2, 3];
/** So many fit into a mark, and each may be so long. The same as in `board/title.rs`. */
export const MOST_LABELS = 4;
export const LABEL_LENGTH = 24;

export interface CardLabel {
  /** Without the exclamation marks. */
  name: string;
  weight: Weight;
}

/** `!!backend` is the label `backend`. The program does the same in `board/labels.rs`. */
export function readCardLabel(label: string): CardLabel {
  const signs = /^[!！]*/.exec(label)![0].length;
  return { name: label.slice(signs).trimStart(), weight: Math.min(signs, MOST_IMPORTANT) as Weight };
}

export const writeCardLabel = ({ name, weight }: CardLabel) => '!'.repeat(weight) + name;

export const sameLabel = (one: string, other: string) =>
  readCardLabel(one).name.toLowerCase() === readCardLabel(other).name.toLowerCase();

export const sameLabels = (some: string[], others: string[]) =>
  some.length === others.length && some.every((label, at) => label === others[at]);

/**
 * What the user typed, as it can stand in a mark: there, `-` and its like
 * separate labels. The program has the last word, because it knows the words for columns.
 */
export function cleanLabel(text: string): string {
  const { name, weight } = readCardLabel(text.replace(/[-/,|+:[\]【】]/g, ' ').trim().replace(/\s+/g, ' '));
  return name && writeCardLabel({ name: [...name].slice(0, LABEL_LENGTH).join(''), weight });
}

/**
 * The labels to show, and how many exclamation marks stand on their own. The
 * user can call a card less important than its labels say; then they are quiet,
 * too. If no label says how important it is, the card does.
 */
export function labelsOf(card: Card): { labels: CardLabel[]; own: Weight } {
  const labels = card.labels.map(readCardLabel).map((label) => ({
    ...label,
    weight: Math.min(label.weight, card.weight) as Weight,
  }));
  const said = labels.some((label) => label.weight === card.weight);
  return { labels, own: said ? 0 : card.weight };
}
