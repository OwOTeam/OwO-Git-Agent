/** Two letters for a name: `DS` for DeepSeek, `Cl` for Claude, one sign for a name in Chinese. */
export function shortName(name: string): string {
  const letters = [...name.trim()].filter((sign) => /[\p{L}\p{N}]/u.test(sign));
  if (/\p{Script=Han}/u.test(letters[0] ?? '')) return letters[0]!;
  const large = letters.filter((sign) => /[\p{Lu}\p{N}]/u.test(sign));
  return (large.length > 1 ? large : letters).slice(0, 2).join('') || '?';
}
