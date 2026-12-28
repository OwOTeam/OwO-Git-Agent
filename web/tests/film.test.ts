import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { Language } from '../src/api/types';
import de from '../src/i18n/de.json';
import en from '../src/i18n/en.json';
import zh from '../src/i18n/zh-CN.json';
import { beatAt, leftAt, lengthsOf, partSeen, placeAfter, placeBefore, roughly, sentenceOf, stepCount, stepLength, stepNumber, total } from '../src/lib/film';
import { readWatched, remember, rememberSeen } from '../src/lib/watched';
import { BASIC, chaptersOf, EXPLAINED, EXTRA } from '../src/logic/chapters';

const TEXTS: Record<Language, Record<string, string>> = { 'zh-CN': zh, en, de };
const LANGUAGES = Object.keys(TEXTS) as Language[];
const say = (language: Language) => (key: string) => TEXTS[language][key]!;

const FILM = [
  { id: 'one', steps: [[{ ms: 1000 }, { ms: 2000 }], [{ ms: 500 }]] },
  { id: 'two', steps: [[{ ms: 4000 }]] },
];
const LENGTHS = [[1000, 3000], [6000]];

describe('the clock of the guide', () => {
  it('goes through the steps and stops at both ends', () => {
    const second = { chapter: 0, step: 1 };
    const last = { chapter: 1, step: 0 };
    expect(placeAfter(FILM, { chapter: 0, step: 0 })).toEqual(second);
    expect(placeAfter(FILM, second)).toEqual(last);
    expect(placeAfter(FILM, last)).toBeNull();
    expect(placeBefore(FILM, last)).toEqual(second);
    expect(placeBefore(FILM, { chapter: 0, step: 0 })).toBeNull();
    expect(stepNumber(FILM, last)).toBe(3);
    expect(stepCount(FILM)).toBe(3);
  });

  it('knows the moment, and stays at the last one until the step is over', () => {
    const [step] = FILM[0]!.steps;
    expect([0, 999, 1000, 2999, 9000].map((time) => beatAt(step!, time))).toEqual([0, 0, 1, 1, 1]);
  });

  it('gives a step as long as it moves, or as long as one reads', () => {
    expect(stepLength([{ ms: 9000 }], 'Short.', 'en')).toBe(9600);
    expect(stepLength([{ ms: 100 }], 'x'.repeat(60), 'en')).toBe(6200);
    // One Chinese character says more than one letter.
    expect(stepLength([{ ms: 100 }], '字'.repeat(22), 'zh-CN')).toBe(6200);
  });

  it('counts what is left and what was seen', () => {
    const place = { chapter: 0, step: 1 };
    expect(leftAt(LENGTHS, place, 1000)).toBe(8000);
    expect(leftAt(LENGTHS, place, 99_000)).toBe(6000);
    expect(partSeen(LENGTHS, place, 1000, 0)).toBe(0.5);
    expect(partSeen(LENGTHS, place, Infinity, 0)).toBe(1);
    expect(partSeen(LENGTHS, place, 1000, 1)).toBe(0);
    expect(partSeen(LENGTHS, { chapter: 1, step: 0 }, 0, 0)).toBe(1);
  });

  it('says times in steps of five', () => {
    expect(roughly(73_400, 'en')).toBe('75 sec');
    expect(roughly(73_400, 'zh-CN')).toBe('75 秒');
    expect(roughly(100, 'en')).toBe('5 sec');
  });
});

describe('the chapters', () => {
  it.each(LANGUAGES)('are said in %s, and the basic ones take no longer than 90 seconds', (language) => {
    const t = say(language);
    for (const chapter of [...BASIC, ...EXTRA]) {
      const { id, steps } = chapter;
      expect(t(`film.${id}`), id).toBeTruthy();
      steps.forEach((_, at) => expect(t(sentenceOf(chapter, at)), sentenceOf(chapter, at)).toBeTruthy());
      // A sentence that nobody sees
      expect(t(sentenceOf(chapter, steps.length)), id).toBeUndefined();
    }
    for (const { id } of EXTRA) expect(t(`film.${id}_text`), id).toBeTruthy();
    expect(total(lengthsOf(BASIC, language, t))).toBeLessThan(90_000);
    for (const [at, steps] of lengthsOf(EXTRA, language, t).entries()) {
      expect(total([steps]), EXTRA[at]!.id).toBeLessThan(25_000);
    }
  });

  it('uses the displayed caption to time an updated step and keeps other step keys', () => {
    const [projects] = BASIC;
    const key = 'film.find_and_add';
    const caption = 'Choose a folder. '.repeat(8);
    const t = (id: string) => id === key ? caption : '';
    expect(sentenceOf(projects, 0)).toBe(key);
    expect(sentenceOf(projects, 1)).toBe('film.projects_2');
    expect(lengthsOf([projects], 'en', t)[0]![0]).toBe(stepLength(projects.steps[0], caption, 'en'));
  });

  it('are found by their names, in their own order', () => {
    expect(chaptersOf(['tasks', 'commit']).map(({ id }) => id)).toEqual(['commit', 'tasks']);
  });

  it('explain the views, except for those that say they do not', () => {
    const missing = Object.entries(EXPLAINED).flatMap(([view, chapter]) => (chapter ? [] : view));
    expect(missing).toEqual(['file', 'wiki', 'github']);
  });
});

describe('what the window remembers', () => {
  let stored: Record<string, string>;
  beforeEach(() => {
    stored = {};
    vi.stubGlobal('localStorage', {
      getItem: (key: string) => stored[key] ?? null,
      setItem: (key: string, value: string) => void (stored[key] = value),
    });
  });
  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it('changes only what it is told to change', () => {
    expect(readWatched()).toEqual({ stopped: null, seen: [], told: false });
    remember({ stopped: 'merge' });
    rememberSeen('commit');
    rememberSeen('commit');
    remember({ told: true });
    expect(readWatched()).toEqual({ stopped: 'merge', seen: ['commit'], told: true });
  });

  it('begins anew with what it cannot read', () => {
    stored['owo-guide'] = '{"stopped": 7, "seen": "all"';
    expect(readWatched()).toEqual({ stopped: null, seen: [], told: false });
    stored['owo-guide'] = '{"stopped": 7, "seen": ["commit", 3], "told": 1}';
    expect(readWatched()).toEqual({ stopped: null, seen: ['commit'], told: false });
  });

  it('goes on without a memory', () => {
    vi.stubGlobal('localStorage', {
      getItem: () => null,
      setItem: () => {
        throw new Error('full');
      },
    });
    expect(() => remember({ told: true })).not.toThrow();
  });
});
