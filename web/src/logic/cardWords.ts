import type { Card, CardSource } from '../api/types';
import type { Translate } from '../i18n';
import type { Found } from '../lib/boardSearch';
import { placeKey, type Place } from '../lib/places';
import { AGENTS } from './agents';

export const placeName = (place: Place, t: Translate) => t(placeKey(place));

/** Continues a conversation in a terminal, in the folder of the project. */
export function resumeCommand({ agent, talk }: CardSource): string {
  return agent === 'claude' ? `claude --resume ${talk}` : `codex resume ${talk}`;
}

/** A conversation without the marks in front of its title. */
export const talkName = ({ title }: CardSource, t: Translate): string =>
  title.replace(/^(\[[^\]]+\]\s*)+/, '') || t('board.untitled');

/** A card for old ticks has no title of its own, only the name of its file. */
export const cardTitle = (card: Card, t: Translate): string =>
  card.finished.length ? t('board.finished', { count: card.finished.length }) : card.title;

/** What holds a card: a file of the project, this program, or only a conversation. */
export type Kept = 'file' | 'program' | 'talk';

export const keptIn = ({ origin }: Card): Kept => (origin === 'file' ? 'file' : origin === 'manual' ? 'program' : 'talk');

/** The quiet line below a title, after where the card is kept: its file or agent, and what is left. */
export function cardLine(card: Card, t: Translate): string {
  if (card.finished.length) return card.title;
  if (card.file) {
    const { path, done, all } = card.file;
    const steps = card.open_steps.length;
    const rest = all ? t('board.file_progress', { done, all }) : steps ? t('board.steps_left', { count: steps }) : '';
    return [rest, path.slice(path.lastIndexOf('/') + 1)].filter(Boolean).join(' · ');
  }
  if (card.open_steps.length) return t('board.steps_left', { count: card.open_steps.length });
  if (card.origin === 'manual') return '';
  // Conversations explain themselves; leftovers say who left them.
  if (card.origin === 'leftover' && card.reason) return t(`board.reason_${card.reason}`);
  return [...new Set(card.sources.map((source) => AGENTS[source.agent]))].join(', ');
}

/** Why it is in its column. Empty for what the user or a model put there. */
export const cardReason = (card: Card, t: Translate) =>
  card.reason && !card.finished.length ? t(`board.reason_${card.reason}`) : '';

/** Stands for a box in a file that is not ticked yet. */
export const hasOpenBox = (card: Card) => typeof card.file?.line === 'number' && card.reason !== 'ticked';

/** What the user marked as resting or waiting. */
export function cardMark(card: Card): 'waiting' | 'paused' | null {
  const open = card.stage === 'doing' || card.stage === 'planned';
  return open && (card.reason === 'waiting' || card.reason === 'paused') ? card.reason : null;
}

/** Enough of a text to see the words that were searched for. */
const AROUND = 60;

/** Where a search found something that the card does not show. */
export function whereFound(found: Found | undefined, words: string[], t: Translate): string | null {
  const because = found?.because;
  if (!because) return null;
  const { spot, text } = because;
  const plain = text.toLowerCase();
  const places = words.map((word) => plain.indexOf(word)).filter((at) => at >= 0);
  const first = places.length ? Math.min(...places) : 0;
  const start = first > AROUND / 2 ? first - AROUND / 2 : 0;
  const part = text.slice(start, start + AROUND * 2).trim();
  const quote = `${start > 0 ? '…' : ''}${part}${start + AROUND * 2 < text.length ? '…' : ''}`;
  return t(`board.found_${spot}`, { text: quote });
}
