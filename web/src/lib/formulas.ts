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
const ALONE = /^\$\$(?!\s)(?:\\[\s\S]|[^\\$])+(?<!\s)\$\$(?![A-Za-z0-9$])/;
const IN_LINE = /^\$(?!\s)((?:\\[\s\S]|[^\\$])+)(?<!\s)\$(?![A-Za-z0-9$])/;
const BLOCK = /^ {0,3}(\$\$(?:\\[\s\S]|\$(?!\$)|[^\\$])+\$\$)[ \t]*(?:\n|$)/;

/** "$5, or US$" has words after a number, and nothing that only a formula has. */
const isMoney = (inside: string) => /^\d/.test(inside) && /(^|[^\p{L}])\p{L}{2}/u.test(inside) && !/[\\{}^_=]/.test(inside);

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
  if (alone) return { raw: alone[0], alone: true };
  const found = WITH_CODE.exec(text) ?? IN_LINE.exec(text);
  if (!found || (found[1] && isMoney(found[1]))) return null;
  return { raw: found[0], alone: false };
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
      for (let at = text.indexOf('$$'); at >= 0; at = text.indexOf('$$', at + 2)) {
        const line = text.lastIndexOf('\n', at) + 1;
        if (line > 0 && at - line <= 3 && !text.slice(line, at).trim()) return line;
      }
      return undefined;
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
