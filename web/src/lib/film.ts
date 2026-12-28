import type { Language } from '../api/types';

/** One moment of a step. The pointer goes to `point` at its start and presses at its end. */
export interface Beat {
  ms: number;
  point?: string;
}
/** One sentence, and what happens meanwhile. */
export type Step = readonly Beat[];
export interface Chapter {
  id: string;
  steps: readonly Step[];
  captions?: readonly (string | undefined)[];
}
export type Film = readonly Chapter[];
export interface Place {
  chapter: number;
  step: number;
}
/** Milliseconds of every step of every chapter. */
export type Lengths = readonly (readonly number[])[];

/** Letters that are read in a second, slowly enough for somebody who also looks at the picture. */
const PACE: Record<Language, number> = { 'zh-CN': 5.5, en: 15, de: 15 };
/** Before the first word is read, and after the last one. */
const AROUND = 2200;
/** The finished picture stays for a moment. */
const REST = 600;

const sum = (numbers: readonly number[]) => numbers.reduce((all, one) => all + one, 0);

/** The key of the sentence of a step, counted from 0. */
export const sentenceOf = (chapter: Chapter, step: number) =>
  chapter.captions?.[step] ?? `film.${chapter.id}_${step + 1}`;

/** At least as long as the picture moves, and as long as one needs to read. */
export const stepLength = (step: Step, sentence: string, language: Language) =>
  Math.max(sum(step.map(({ ms }) => ms)) + REST, (sentence.length / PACE[language]) * 1000 + AROUND);

export const lengthsOf = (film: Film, language: Language, t: (key: string) => string): Lengths =>
  film.map((chapter) => chapter.steps.map((step, at) => stepLength(step, t(sentenceOf(chapter, at)), language)));

export const total = (lengths: Lengths) => sum(lengths.map(sum));

/** Which moment of a step it is. The last one goes on until the step is over. */
export function beatAt(step: Step, time: number): number {
  let passed = 0;
  const at = step.findIndex(({ ms }) => time < (passed += ms));
  return at < 0 ? step.length - 1 : at;
}

export function placeAfter(film: Film, { chapter, step }: Place): Place | null {
  if (step + 1 < film[chapter]!.steps.length) return { chapter, step: step + 1 };
  return chapter + 1 < film.length ? { chapter: chapter + 1, step: 0 } : null;
}

export function placeBefore(film: Film, { chapter, step }: Place): Place | null {
  if (step > 0) return { chapter, step: step - 1 };
  return chapter > 0 ? { chapter: chapter - 1, step: film[chapter - 1]!.steps.length - 1 } : null;
}

/** The step among all of them, from 1. */
export const stepNumber = (film: Film, { chapter, step }: Place) =>
  sum(film.slice(0, chapter).map(({ steps }) => steps.length)) + step + 1;

export const stepCount = (film: Film) => sum(film.map(({ steps }) => steps.length));

/** Milliseconds up to the end of the film. */
export function leftAt(lengths: Lengths, { chapter, step }: Place, time: number): number {
  const here = sum(lengths[chapter]!.slice(step)) - Math.min(time, lengths[chapter]![step]!);
  return here + total(lengths.slice(chapter + 1));
}

/** Part of a chapter that is over, from 0 to 1. */
export function partSeen(lengths: Lengths, place: Place, time: number, chapter: number): number {
  if (chapter !== place.chapter) return chapter < place.chapter ? 1 : 0;
  const steps = lengths[chapter]!;
  return (sum(steps.slice(0, place.step)) + Math.min(time, steps[place.step]!)) / sum(steps);
}

/** In steps of five, so that the number does not flicker: `75 sec`. */
export const roughly = (ms: number, language: Language) =>
  new Intl.NumberFormat(language, { style: 'unit', unit: 'second', unitDisplay: 'short' })
    .format(Math.max(5, Math.round(ms / 5000) * 5))
    // As everywhere else in Chinese, a number stands apart.
    .replace(/(\d)(?=\p{Script=Han})/gu, '$1 ');
