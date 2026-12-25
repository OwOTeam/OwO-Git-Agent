import { readFormula, type FormulaJob } from './formula';

addEventListener('message', ({ data }: MessageEvent<FormulaJob>) => postMessage(readFormula(data)));
postMessage('ready');
