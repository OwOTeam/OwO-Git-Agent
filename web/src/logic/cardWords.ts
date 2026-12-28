import type { Agent, Card, CardSource, CardWorker, TaskSummary } from '../api/types';
import type { Translate } from '../i18n';
import type { Found } from '../lib/boardSearch';
import { groupKey, NO_MODEL, NOBODY, workersOf, type Grouping } from '../lib/cardGroups';
import { modelName } from '../lib/modelName';
import { placeKey, type Place } from '../lib/places';
import { AGENT_NAMES } from './agents';
import { taskLabel } from './taskList';

export const placeName = (place: Place, t: Translate) => t(placeKey(place));

/** Continues a conversation in a terminal, in the folder of the project. */
export function resumeCommand({ agent, talk }: CardSource): string {
  return agent === 'claude' ? `claude --resume ${talk}` : `codex resume ${talk}`;
}

/** A conversation without the marks in front of its title. */
export const talkName = ({ title }: Pick<CardSource, 'title'>, t: Translate): string =>
  title.replace(/^(\[[^\]]+\]\s*)+/, '') || t('board.untitled');

/** A card for old ticks has no title of its own, only the name of its file. */
export const cardTitle = (card: Card, t: Translate): string =>
  card.finished.length ? t('board.finished', { count: card.finished.length }) : card.title;

/** What holds a card: a file of the project, this program, or only a conversation. */
export type Kept = 'file' | 'program' | 'talk';

export const keptIn = ({ origin }: Card): Kept => (origin === 'file' ? 'file' : origin === 'manual' ? 'program' : 'talk');

/** `Claude Code – Opus 5.6 – Fix the login`, as far as it is known. Nothing is guessed. */
export const workerName = ({ agent, model, title }: { agent: Agent; model?: string | null; title: string }, t: Translate, task?: TaskSummary) =>
  [...(task?.route ? [taskLabel(task)] : [AGENT_NAMES[agent], model && modelName(model)]), title && talkName({ title }, t)].filter(Boolean).join(' – ');

/** Who said the words of a source, and with which model. */
export const sourceName = (card: Card, { agent, talk }: CardSource, t: Translate) =>
  workerName({ agent, model: card.workers.find((worker) => worker.talk === talk)?.model, title: '' }, t);

/** For everything that opens a conversation. */
export const sourceOf = ({ agent, talk, title, at }: CardWorker): CardSource => ({ agent, talk: talk ?? '', title, at, quote: '' });

/** Who works on a card. The conversation is left out where the card has its name already. */
export function cardWho(card: Card, t: Translate, tasks?: ReadonlyMap<string, TaskSummary>, cost?: (task: TaskSummary) => string): string {
  const [latest, ...others] = workersOf(card);
  if (!latest) return '';
  const isNamed = (card.origin === 'leftover' && !latest.claimed) || talkName(latest, t) === card.title;
  const task = latest.task ? tasks?.get(latest.task) : undefined;
  const name = workerName({ ...latest, title: isNamed ? '' : latest.title }, t, task);
  return [name, task && cost?.(task), task?.result && t('error.nothing_done'),
    others.length > 0 && t('board.who_more', { count: others.length })].filter(Boolean).join(' · ');
}

/** What the cards of a group have in common. */
export function groupName(card: Card, by: Grouping, t: Translate): string {
  const key = groupKey(card, by);
  if (key === NOBODY) return t('board.group_nobody');
  if (key === NO_MODEL) return t('board.group_no_model');
  if (by === 'agent') return AGENT_NAMES[key as Agent];
  return by === 'model' ? modelName(key) : talkName(workersOf(card)[0]!, t);
}

/** The quiet line below a title, after where the card is kept: its file, and what is left. */
export function cardLine(card: Card, t: Translate): string {
  if (card.finished.length) return card.title;
  if (card.file) {
    const { path, done, all } = card.file;
    const steps = card.open_steps.length;
    const rest = all ? t('board.file_progress', { done, all }) : steps ? t('board.steps_left', { count: steps }) : '';
    return [rest, path.slice(path.lastIndexOf('/') + 1)].filter(Boolean).join(' · ');
  }
  if (card.open_steps.length) return t('board.steps_left', { count: card.open_steps.length });
  // Leftovers say who left them.
  return card.origin === 'leftover' && card.reason ? t(`board.reason_${card.reason}`) : '';
}

/** Why it is in its column. Empty for what the user or a model put there. */
export function cardReason(card: Card, t: Translate) {
  if (card.finished.length) return '';
  if (needsTick(card)) return t('board.unticked');
  if (!card.reason) return '';
  if (card.origin === 'file' && ['marked', 'waiting', 'paused'].includes(card.reason)) return t('board.file_mark');
  return t(`board.reason_${card.reason}`);
}

/** Stands for a box in a file that is not ticked yet. */
export const hasOpenBox = (card: Card) => typeof card.file?.line === 'number' && card.reason !== 'ticked';

export const needsTick = (card: Card) => card.stage === 'done' && hasOpenBox(card);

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
