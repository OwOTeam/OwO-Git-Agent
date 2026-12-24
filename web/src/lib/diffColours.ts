import type { FileDiff, Hunk } from '../api/types';
import { highlightLines, languageOf, tooLong, type Piece } from './highlight';

/** For every hunk and every line of it. */
export type DiffColours = (Piece[] | undefined)[][];

/**
 * Both versions are coloured on their own, because only together with its
 * neighbours does a line say whether it is inside a comment or a text.
 */
function colour({ lines }: Hunk, language: string): (Piece[] | undefined)[] {
  const side = (other: string) => {
    const own = lines.filter((line) => line.kind !== other && line.kind !== 'no_newline');
    return highlightLines(own.map((line) => line.text).join('\n'), language)[Symbol.iterator]();
  };
  const [before, after] = [side('added'), side('removed')];
  return lines.map(({ kind }) => {
    if (kind === 'no_newline') return undefined;
    const old = kind === 'added' ? undefined : before.next().value;
    return kind === 'removed' ? old : after.next().value;
  });
}

export const diffText = (diff: FileDiff) =>
  diff.hunks.flatMap((hunk) => hunk.lines.map((line) => line.text)).join('\n');

/** Null if the language is not known, `too_long` if it would take too long. */
export function colourDiff(diff: FileDiff): DiffColours | 'too_long' | null {
  const language = languageOf(diff.path);
  if (!language) return null;
  return tooLong(diffText(diff)) ? 'too_long' : diff.hunks.map((hunk) => colour(hunk, language));
}
