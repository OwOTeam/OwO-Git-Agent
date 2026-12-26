/** The heading under which the change log says the same once more, shorter, in English. */
const ENGLISH = /^### English summary\s*$/m;
/** Points to it, and is of no use once only one language is shown. */
const POINTER = /^\*An English summary is at the end\.\*\s*$/m;

/** What a version brought, as the change log tells it. Empty if it is not in there. */
export function sectionOf(log: string, version: string): string {
  const [, ...sections] = log.split(/^## /m);
  const section = sections.find((text) => text.startsWith(`[${version}]`));
  return section?.slice(section.indexOf('\n') + 1).trim() ?? '';
}

/** Only the part in the language of the page. Whoever does not read Chinese gets the English one. */
export function inLanguage(notes: string, language: string): string {
  const found = ENGLISH.exec(notes);
  if (!found) return notes.trim();
  const [own, english] = [notes.slice(0, found.index), notes.slice(found.index + found[0].length)];
  return (language.startsWith('zh') ? own.replace(POINTER, '') : english).trim();
}
