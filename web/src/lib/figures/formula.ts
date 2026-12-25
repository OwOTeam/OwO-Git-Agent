import temml from 'temml';
import { excerpt, type Flaw } from './flaw';
import { clean, type Piece } from './mathml';

export interface FormulaJob {
  text: string;
  /** On a line of its own, where sums and fractions get more room. */
  alone: boolean;
}

export interface Formula {
  piece: Piece;
  /** How many elements and words it has. */
  size: number;
}

/** Some hundred characters can stand for a million elements. This many appear in a tenth of a second. */
const MOST = 3_000;
/** A box measures what is in it several times, and so does the box around that one. */
const DEEPEST = 60;

/** Counts the parts of a formula, or stops as soon as there are too many. */
function sizeOf(piece: Piece | string, deep = 1): number {
  if (typeof piece === 'string') return 1;
  if (deep > DEEPEST) return Infinity;
  let size = 1;
  for (const child of piece.children) {
    size += sizeOf(child, deep + 1);
    if (size > MOST) return Infinity;
  }
  return size;
}

/** Turns what is written into what the browser can draw by itself. */
export function readFormula({ text, alone }: FormulaJob): Formula | Flaw {
  try {
    const tree = temml.__renderToMathMLTree(text, {
      displayMode: alone,
      throwOnError: true,
      // No links, pictures, classes or styles of the author.
      trust: false,
      // In em and in points. Nobody gets a line as long as the street.
      maxSize: [40, 400],
      maxExpand: 1000,
      // Between two lines, as words do.
      wrap: alone ? 'none' : 'tex',
    });
    const [piece] = clean(tree);
    if (typeof piece !== 'object') return { reason: 'unfinished' };
    const size = sizeOf(piece);
    return size > MOST ? { reason: 'large' } : { piece, size };
  } catch (error) {
    const { position, message } = error as { position?: number; message: string };
    // Too deep, or a shorthand that stands for itself.
    if (error instanceof RangeError || /too many expansions/i.test(message)) return { reason: 'large' };
    const near = position === undefined ? '' : excerpt(text.slice(position));
    return near ? { reason: 'wrong', near } : { reason: 'unfinished' };
  }
}
