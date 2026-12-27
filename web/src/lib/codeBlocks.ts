import { tooLong } from './codeSize';
import { blockSyntax, inlineSyntax, syntaxPieces, type Syntax } from './textCode';

type Highlighter = Parameters<typeof syntaxPieces>[2];
type Code = { text: string; syntax?: Syntax; long?: boolean };

/** Read the code only after the Markdown has been cleaned. */
export function readCode(part: DocumentFragment): Code[] {
  return [...part.querySelectorAll<HTMLElement>('code')].map((node) => {
    const text = node.textContent ?? '';
    const block = node.parentElement?.tagName === 'PRE';
    const long = tooLong(text);
    const syntax = long ? undefined : block ? blockSyntax(text, node.dataset.lang) : inlineSyntax(text);
    return { text, syntax, long: block && long };
  });
}

/** Adds colours to a copy of the cleaned text. Only text nodes and spans are created. */
export function colourBlocks(part: DocumentFragment, codes: Code[], note: string, highlighter?: Highlighter) {
  const painted = part.cloneNode(true) as DocumentFragment;
  const nodes = painted.querySelectorAll<HTMLElement>('code');
  codes.forEach(({ text, syntax, long }, at) => {
    const code = nodes[at]!;
    if (long) {
      const line = document.createElement('p');
      line.className = 'code-note';
      line.textContent = note;
      code.parentElement!.before(line);
    }
    if (!syntax) return;
    const pieces = syntaxPieces(text, syntax, highlighter);
    if (!pieces.some((piece) => piece.kind)) return;
    const content = document.createDocumentFragment();
    for (const piece of pieces) {
      if (!piece.kind) content.append(piece.text);
      else {
        const span = document.createElement('span');
        span.className = 'code-' + piece.kind;
        span.textContent = piece.text;
        content.append(span);
      }
    }
    code.replaceChildren(content);
  });
  return painted;
}
