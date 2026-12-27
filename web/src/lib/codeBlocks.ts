import { commandPieces } from './commandColours';
import { guessLanguage, highlight, languageOf, tooLong } from './highlight';

/** Gives the blocks of code in a cleaned text their colours. `note` stands where that takes too long. */
export function colourBlocks(part: DocumentFragment, note: string) {
  for (const code of part.querySelectorAll<HTMLElement>('pre > code')) {
    const text = code.textContent ?? '';
    const name = code.dataset.lang;
    // Whoever names a language that is not known here had a reason for it.
    if (name && !languageOf(name)) continue;
    if (tooLong(text)) {
      const line = document.createElement('p');
      line.className = 'code-note';
      line.textContent = note;
      code.parentElement!.before(line);
      continue;
    }
    const language = name ? languageOf(name) : guessLanguage(text);
    if (!language) continue;
    code.replaceChildren(
      // The library knows only the words of the shell itself, not `git` or `npm`.
      ...(/^(bash|sh)$/.test(language) ? commandPieces(text) : highlight(text, language)).map((piece) => {
        if (!piece.kind) return piece.text;
        const span = document.createElement('span');
        span.className = `code-${piece.kind}`;
        span.textContent = piece.text;
        return span;
      }),
    );
  }
}
