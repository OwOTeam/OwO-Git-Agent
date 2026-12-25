/** The text of a file with these rules at its end. What is in it already is not written twice. */
export function withRules(text: string, rules: string[]): string {
  const known = new Set(text.split(/\r?\n/));
  const fresh = [...new Set(rules)].filter((rule) => !known.has(rule));
  if (!fresh.length) return text;
  return `${text}${text && !text.endsWith('\n') ? '\n' : ''}${fresh.join('\n')}\n`;
}
