import { describe, expect, it } from 'vitest';
import { LANGUAGE_IDS, NAME_GROUPS, namesFor, nicknameFor, SOMEBODY, type NamePool } from '../src/lib/nicknames';

const REQUIRED_LANGUAGES = [
  'en', 'de', 'fr', 'es', 'pt', 'it', 'sv', 'pl', 'tr', 'vi',
  'hi-Latn', 'id', 'sw', 'zh', 'ja', 'ko', 'ru', 'el', 'ar', 'he',
];

const BANNED_COMBINATIONS = [
  'Taylor Swift', 'Tom Hanks', 'Michael Jordan', 'Bill Gates', 'Steve Jobs',
  'Elon Musk', 'Brad Pitt', 'Emma Watson', 'Jack Ma', 'Yao Ming',
  'Bruce Lee', 'Jackie Chan', 'Albert Einstein', 'Angela Merkel', 'Hans Zimmer',
  'Marie Curie', 'Pablo Picasso', 'Cristiano Ronaldo', 'Lionel Messi', 'Leonardo da Vinci',
  'Barack Obama', 'Donald Trump', 'Joe Biden', 'Vladimir Putin', 'Hayao Miyazaki',
  'Haruki Murakami', 'Sergio Ramos', 'Ingrid Bergman', 'Gustavo Lima', 'Will Turner',
  'Alex Turner', 'Ben Foster', 'Diego Torres', 'Li Na', 'Zhang Wei',
  '이지은', '김수현', '박서준', '최지우', '이서진', '김지민', '李娜', '马云',
];

const BANNED_WORDS = new Set([
  'claude', 'codex', 'gemini', 'antigravity', 'openai', 'anthropic', 'deepseek',
  'gpt', 'opus', 'sonnet', 'haiku', 'flash', 'pro', 'ultra', 'max', 'mini',
  'nano', 'turbo', 'omni', 'llama', 'mistral', 'qwen', 'grok', 'copilot',
  'cursor', 'devin', 'windsurf', 'bard', 'pm', 'dev', 'qa', 'ops', 'design',
  'docs', 'agent', 'bot', 'ai', 'admin', 'root', 'assistant', 'helper', 'lead',
  'chief', 'owner', 'user', 'system', 'model',
  'jesus', 'christ', 'allah', 'yahweh', 'buddha', 'krishna', 'rama', 'shiva',
  'vishnu', 'ganesh', 'lakshmi', 'saraswati', 'durga', 'kali', 'hanuman', 'dewi',
  'indra', 'muhammad', 'mohammed', 'ahmed', 'ibrahim', 'moses', 'moshe', 'abraham',
  'david', 'solomon', 'maryam', 'fatima', 'aisha', 'siddharth', 'meenakshi',
  'ιησούς', 'χριστός', 'δίας', 'αθηνά', 'απόλλων', 'ήρα',
]);

function poolsOf(): { group: string; pool: NamePool }[] {
  return NAME_GROUPS.flatMap((group) => [
    { group: group.id, pool: group },
    ...(group.alt ? [{ group: group.id, pool: group.alt }] : []),
  ]);
}

function allNames(pool: NamePool): string[] {
  const combine = (givens: readonly string[], families: readonly string[]) => {
    const sep = pool.spaced ? ' ' : '';
    const joined = families.flatMap((family) =>
      givens.flatMap((given) => [
        ...(pool.order === 'given-first' ? [] : [`${family}${sep}${given}`]),
        ...(pool.order === 'family-first' ? [] : [`${given}${sep}${family}`]),
      ]),
    );
    return [...givens, ...joined];
  };
  return [
    ...combine(pool.given, pool.family),
    ...(pool.givenF && pool.familyF ? combine(pool.givenF, pool.familyF) : []),
  ];
}

describe('nicknames', () => {
  it('covers all required languages with roughly equal share across 1,000 keys', () => {
    for (const lang of REQUIRED_LANGUAGES) expect(LANGUAGE_IDS).toContain(lang);
    const counts = new Map<string, number>();
    const scripts = new Set<string>();
    let soloCount = 0;
    let fullCount = 0;

    for (let at = 0; at < 1000; at++) {
      const one = nicknameFor(`session-${at}`);
      expect(one.lang).toMatch(/^[a-z]{2,3}(-[A-Z][a-z]{3})?$/);
      expect(one.dir).toBe(one.lang === 'ar' || one.lang === 'he' ? 'rtl' : 'ltr');
      const base = one.lang.startsWith('zh-') ? 'zh' : one.lang;
      counts.set(base, (counts.get(base) ?? 0) + 1);
      scripts.add(one.lang);
      const isFull = one.text.includes(' ') || (['zh-Hans', 'ko'].includes(one.lang) && [...one.text].length >= 3);
      if (isFull) fullCount++;
      else soloCount++;
    }

    for (const lang of REQUIRED_LANGUAGES) {
      const seen = counts.get(lang) ?? 0;
      expect(seen, `language ${lang} count`).toBeGreaterThanOrEqual(20);
      expect(seen, `language ${lang} count`).toBeLessThanOrEqual(85);
    }
    expect(scripts.has('zh-Latn')).toBe(true);
    expect(scripts.has('zh-Hans')).toBe(true);
    expect(scripts.has('ar')).toBe(true);
    expect(scripts.has('he')).toBe(true);
    expect(soloCount).toBeGreaterThan(250);
    expect(fullCount).toBeGreaterThan(250);
  });

  it('always returns the same nickname for the same key', () => {
    const keys = ['', 'lead', 'lead:names', 'conv-abc-123', '对话-日本語-🚀', '__proto__', 'constructor', 'toString'];
    for (const key of keys) {
      expect(nicknameFor(key)).toEqual(nicknameFor(key));
      expect(namesFor([key]).get(key)).toEqual(nicknameFor(key));
    }
  });

  it('assigns unique nicknames in input order so earlier keys keep their first choice', () => {
    const seen = new Map<string, string>();
    let first = '';
    let second = '';
    for (let at = 0; at < 20_000; at++) {
      const key = `k-${at}`;
      const text = nicknameFor(key).text.toLowerCase();
      const prev = seen.get(text);
      if (prev) {
        first = prev;
        second = key;
        break;
      }
      seen.set(text, key);
    }
    expect(first).not.toBe('');
    expect(second).not.toBe('');

    const ab = namesFor([first, second]);
    expect(ab.get(first)).toEqual(nicknameFor(first));
    expect(ab.get(second)!.text.toLowerCase()).not.toBe(ab.get(first)!.text.toLowerCase());

    const ba = namesFor([second, first]);
    expect(ba.get(second)).toEqual(nicknameFor(second));
    expect(ba.get(first)!.text.toLowerCase()).not.toBe(ba.get(second)!.text.toLowerCase());

    const many = Array.from({ length: 500 }, (_, at) => `desk-${at}`);
    const map = namesFor([...many, many[0]!]);
    expect(map.size).toBe(500);
    expect(new Set([...map.values()].map((one) => one.text.toLowerCase())).size).toBe(500);
  });

  it('keeps every possible name within 18 characters, unique, non-brand, and free of banned combos', () => {
    const banned = new Set(BANNED_COMBINATIONS.map((name) => name.toLowerCase()));
    const allGivenAcrossGroups = new Set<string>();
    const allFamilyAcrossGroups = new Set<string>();

    for (const { group, pool } of poolsOf()) {
      const checkList = (items: readonly string[], label: string) => {
        const local = new Set<string>();
        for (const item of items) {
          const norm = item.toLowerCase();
          expect(local.has(norm), `duplicate ${label} "${item}" in ${group}`).toBe(false);
          local.add(norm);
          for (const word of norm.split(/\s+/)) {
            expect(BANNED_WORDS.has(word), `banned word "${word}" in ${group} ${label}`).toBe(false);
          }
        }
      };

      checkList(pool.given, 'given');
      checkList(pool.family, 'family');
      if (pool.givenF) checkList(pool.givenF, 'givenF');
      if (pool.familyF) checkList(pool.familyF, 'familyF');

      // Ensure no duplicate given/family entries across different groups or pools.
      for (const item of [...pool.given, ...(pool.givenF ?? [])]) {
        const norm = item.toLowerCase();
        expect(allGivenAcrossGroups.has(norm), `cross-group duplicate given "${item}" in ${group}`).toBe(false);
        allGivenAcrossGroups.add(norm);
      }
      // Within gendered Slavic pools, indeclinable surnames are intentionally shared between family and familyF.
      for (const item of new Set([...pool.family, ...(pool.familyF ?? [])])) {
        const norm = item.toLowerCase();
        expect(allFamilyAcrossGroups.has(norm), `cross-group duplicate family "${item}" in ${group}`).toBe(false);
        allFamilyAcrossGroups.add(norm);
      }

      for (const full of allNames(pool)) {
        expect(full.length, `"${full}" (${group}) UTF-16 length`).toBeLessThanOrEqual(18);
        expect([...full].length, `"${full}" (${group}) code point length`).toBeLessThanOrEqual(18);
        expect(banned.has(full.toLowerCase()), `banned combination "${full}" in ${group}`).toBe(false);
      }
    }
  });

  it('writes Chinese names in Latin letters in both orders', () => {
    // As in “Wang Liang” and “TingZheng Zhang”.
    const { family } = NAME_GROUPS.find(({ id }) => id === 'zh')!;
    const names = Array.from({ length: 5_000 }, (_, at) => nicknameFor(`order-${at}`)).filter(({ lang, text }) => lang === 'zh-Latn' && text.includes(' '));
    const familyFirst = names.filter(({ text }) => family.includes(text.split(' ')[0]!));
    expect(familyFirst.length).toBeGreaterThan(10);
    expect(names.length - familyFirst.length).toBeGreaterThan(10);
  });

  it('never puts two names together that are somebody whom many people know', () => {
    const names = new Set(Array.from({ length: 200_000 }, (_, at) => nicknameFor(`known-${at}`).text));
    // Enough to have seen nearly every pair, so that the list is what keeps them out.
    expect(names.size).toBeGreaterThan(7_000);
    expect([...SOMEBODY].filter((name) => names.has(name))).toEqual([]);
  });

  it('keeps grammatical gender agreement for Russian and Polish surnames', () => {
    for (let at = 0; at < 600; at++) {
      const one = nicknameFor(`slavic-${at}`);
      if (one.lang === 'ru' && one.text.includes(' ')) {
        const [first, last] = one.text.split(' ') as [string, string];
        const female = NAME_GROUPS.find((group) => group.id === 'ru')!.givenF!.includes(first);
        expect(last.endsWith('а'), `ru gender mismatch: ${one.text}`).toBe(female);
      }
      if (one.lang === 'pl' && one.text.includes(' ')) {
        const [first, last] = one.text.split(' ') as [string, string];
        const female = NAME_GROUPS.find((group) => group.id === 'pl')!.givenF!.includes(first);
        if (/(?:ski|ska)$/i.test(last)) expect(last.endsWith('a'), `pl gender mismatch: ${one.text}`).toBe(female);
      }
    }
  });
});
