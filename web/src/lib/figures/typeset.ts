import 'temml/dist/Temml-STIX2.css';
import { drawer } from './drawer';
import type { FormulaJob } from './formula';
import { build, type Piece } from './mathml';

const formulas = drawer<FormulaJob, Piece, Piece>({
  start: () => new Worker(new URL('./formulaWorker.ts', import.meta.url), { type: 'module' }),
  limit: 2_000,
  make: (piece) => piece,
  most: 2_000,
});

export const { known, draw } = formulas;
export { build };
