import 'temml/dist/Temml-STIX2.css';
import { drawer } from './drawer';
import type { Formula, FormulaJob } from './formula';
import { build } from './mathml';
import { turns } from './turns';

/** Elements of all formulas on the page together. A book with thousands of them has fewer; more make every movement slow. */
const MOST = 50_000;

export const { known, draw } = drawer<FormulaJob, Formula, Formula>({
  start: () => new Worker(new URL('./formulaWorker.ts', import.meta.url), { type: 'module' }),
  limit: 2_000,
  make: (formula) => formula,
  most: 4 * MOST,
  weigh: ({ size }) => size,
});

/** Elements that are made in one go. It takes about as long as somebody needs to notice. */
export const inTurns = turns(1_500);

let room = MOST;
/** Whether the page can take that many more. Whoever takes them gives them back. */
export const take = (size: number) => {
  if (size > room) return false;
  room -= size;
  return true;
};
export const giveBack = (size: number) => void (room += size);

export { build };
