import { looksLikeCommand, promptLine } from './commandColours';

/**
 * What gives a language away, clearest first. The guesses of the library are
 * wrong for short pieces: it takes Python for CSS and Rust for C#.
 */
const SIGNS: [string, RegExp][] = [
  ['diff', /^(diff --git |@@ .* @@|--- \S+\n\+\+\+ )/m],
  ['bash', /^#!.*\b(ba|z)?sh\b/],
  ['python', /^#!.*\bpython/],
  ['xml', /^\s*<(\?xml|!doctype|[a-z][\w-]*[\s>/])[\s\S]*(<\/|\/>)/i],
  ['php', /<\?php/],
  ['cpp', /^#include\s*[<"]/m],
  ['rust', /\bfn \w+\s*[(<]|\blet mut \w|\b(println|vec|format)!|^\s*(pub )?(impl|mod|use) [\w:<]+/m],
  ['go', /^package \w+\s*$|^func (\(\w+ \*?\w+\) )?\w*\(/m],
  ['python', /^\s*(async )?(def \w+\(.*\).*|class \w+.*|for \w+.* in .*|if .*|with .*):\s*$|^from [\w.]+ import /m],
  ['csharp', /^using [\w.]+;|\bnamespace [\w.]+/m],
  ['java', /\bpublic (static |final )*(class|interface|void|enum) /],
  ['kotlin', /\bfun \w+\(|\bval \w+ = /],
  [
    'typescript',
    /\b(const|let|var) [\w{[][^=\n]*=|=> [\w({]|\bfunction\b.*\(|^(import|export) .*['"{]|^interface \w+ \{/m,
  ],
  [
    'sql',
    /^\s*(select\b[\s\S]+\bfrom|insert into|update \w+ set|delete from|create (table|index|view)|alter table)\b/i,
  ],
  ['css', /^[.#@:\w][^{}\n;]*\{\s*[\w-]+\s*:[^{}]*\}/m],
  ['ini', /^\[[\w.\- "]+\]\s*$[\s\S]*^[\w.-]+\s*=/m],
];
const YAML = /^(\s*(- )?[\w."'/-]+:( .*)?|\s*- .*|\s*#.*|---)$/;
const shellLine = (line: string) =>
  promptLine(line) || looksLikeCommand(line, true) || /^\s*(#|\w+=\S*\s+\w)|^\s+-|\\\s*$/.test(line);

function guess(text: string, shell: boolean): string | null {
  const start = text.slice(0, 4000);
  if (/^\s*[[{]/.test(start)) {
    try {
      JSON.parse(text);
      return 'json';
    } catch {
      // Something else that begins with a bracket.
    }
  }
  const sign = SIGNS.find(([, pattern]) => pattern.test(start));
  if (sign) return sign[0];
  const lines = start.split('\n').filter((line) => line.trim());
  if (shell && lines.length && lines.every(shellLine)) return 'bash';
  // A single "word: something" is a sentence as often as it is a setting.
  return lines.length > 2 && lines.every((line) => YAML.test(line)) ? 'yaml' : null;
}

/** For code whose language nobody named. Null rather than a wrong guess. */
export const guessLanguage = (text: string) => guess(text, true);

/** Inline shell commands have already had their own, stricter check. */
export function guessInlineLanguage(text: string) {
  const language = guess(text, false);
  if (language === 'rust' && /^\s*(?:pub )?(?:impl|mod|use)\b/.test(text) && !/::|[{};]/.test(text)) return null;
  if (language === 'csharp' && /^\s*namespace\b/.test(text) && !/[;{]/.test(text)) return null;
  return language;
}
