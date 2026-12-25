const NAMES: Record<string, string> = { go: 'Go', plus: 'Plus', pro: 'Pro', prolite: 'Pro Lite', promax: 'Pro Max', team: 'Team' };
const GROUPS: [RegExp, string][] = [
  [/business/, 'Business'],
  [/^ent/, 'Enterprise'],
  [/^edu/, 'Edu'],
];

/** The name of a subscription, from the word Codex has for it. `free` is left to be translated, and `null` says nothing. */
export function planKind(word: string | null): string | null {
  if (!word || word === 'free') return word || null;
  return NAMES[word] ?? GROUPS.find(([pattern]) => pattern.test(word))?.[1] ?? null;
}
