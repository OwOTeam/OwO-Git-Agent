import temml from 'temml';
import { excerpt, type Flaw } from './flaw';
import { clean, type Piece } from './mathml';

export interface FormulaJob {
  text: string;
  /** On a line of its own, where sums and fractions get more room. */
  alone: boolean;
}

/** Turns what is written into what the browser can draw by itself. */
export function readFormula({ text, alone }: FormulaJob): Piece | Flaw {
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
    const [formula] = clean(tree);
    return typeof formula === 'object' ? formula : { reason: 'unfinished' };
  } catch (error) {
    const { position, message } = error as { position?: number; message: string };
    // Too deep, or a shorthand that stands for itself.
    if (error instanceof RangeError || /too many expansions/i.test(message)) return { reason: 'large' };
    const near = position === undefined ? '' : excerpt(text.slice(position));
    return near ? { reason: 'wrong', near } : { reason: 'unfinished' };
  }
}
