import type { TokenizerAndRendererExtension } from 'marked';

interface Found {
  /** With its signs, as it was written. */
  raw: string;
  /** On a line of its own. */
  alone: boolean;
}

/** Longer ones stay text. It also keeps the search for the second sign short. */
const MOST = 5_000;
const LETTER = /[A-Za-z0-9$\\]$/;
/** The sign that closes has no space before it, and no letter or number after it. */
const WITH_CODE = /^\$`[^`\n]+`\$(?![A-Za-z0-9])/;
const ALONE = /^\$\$(?!\s)((?:\\[^`]|[^\\$`])+)(?<!\s)\$\$(?![A-Za-z0-9$])/;
const IN_LINE = /^\$(?!\s)((?:\\[^`]|[^\\$`])+)(?<!\s)\$(?![A-Za-z0-9$])/;
const BLOCK = /^ {0,3}(\$\$(?:\\[^`]|\$(?!\$)|[^\\$`])+\$\$)[ \t]*(?:\n|$)/;

/** Two letters in a row, or one of a script that writes a word with it. */
const WORD = /(^|[^\p{L}])\p{L}{2}|[\p{sc=Han}\p{sc=Hiragana}\p{sc=Katakana}\p{sc=Hangul}]/u;
/** "$5, or US$" has words after a number, and nothing that only a formula has. */
const isMoney = (inside: string) => /^\d/.test(inside) && WORD.test(inside) && !/[\\{}^_=]/.test(inside);

/** `${A}/${B}` and `$(a)/$(b)`: the second sign begins the next name. A single `$f$(x)` is a formula. */
const isCommand = (inside: string, after: string) => /^[{(]/.test(inside) && after.startsWith(inside[0]!);

/**
 * A formula at the beginning of a text, written as on GitHub: `$…$`,
 * `` $`…`$ `` or `$$…$$`. Prices and names such as `$HOME` are more common in
 * a text than formulas, so whatever is in doubt stays text. `before` is what
 * stands in front of it.
 */
export function formulaAt(rest: string, before = ''): Found | null {
  if (LETTER.test(before)) return null;
  const text = rest.slice(0, MOST);
  const alone = ALONE.exec(text);
  const found = alone ?? WITH_CODE.exec(text) ?? IN_LINE.exec(text);
  if (!found) return null;
  const [raw, inside] = found;
  if (inside && (isMoney(inside) || isCommand(inside, text.slice(raw.length)))) return null;
  return { raw, alone: alone !== null };
}

/** What is between the signs. */
export const insideOf = (raw: string) => (/^\$[$`]/.test(raw) ? raw.slice(2, -2) : raw.slice(1, -1)).trim();

const escape = (text: string) => text.replace(/[&<>"]/g, (sign) => `&#${sign.charCodeAt(0)};`);
const render = (raw: string, alone: boolean) => `<span data-formula="${alone ? 'alone' : 'line'}">${escape(raw)}</span>`;

/** For `marked`. The page gets the text of the formula, marked as one, and draws it afterwards. */
export const formulas: TokenizerAndRendererExtension[] = [
  {
    name: 'formulaBlock',
    level: 'block',
    start(text) {
      // Asked again for every paragraph, so it must not look further than that one.
      const end = text.search(/\n[ \t]*\n/);
      const line = (end < 0 ? text : text.slice(0, end)).search(/\n {0,3}\$\$/);
      return line < 0 ? undefined : line + 1;
    },
    tokenizer(text) {
      const found = BLOCK.exec(text.slice(0, MOST));
      return found && insideOf(found[1]!) ? { type: 'formulaBlock', raw: found[0], text: found[1] } : undefined;
    },
    renderer: ({ text }) => `<p>${render(text, true)}</p>\n`,
  },
  {
    name: 'formula',
    level: 'inline',
    start: (text) => {
      const at = text.indexOf('$');
      return at < 0 ? undefined : at;
    },
    tokenizer(text, tokens) {
      const found = formulaAt(text, tokens.at(-1)?.raw);
      return found ? { type: 'formula', ...found } : undefined;
    },
    renderer: ({ raw, alone }) => render(raw, alone),
  },
];
