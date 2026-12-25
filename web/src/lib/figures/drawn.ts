import type { DiagramJob, Sketch } from './diagram';
import { drawer } from './drawer';

export interface Drawing extends Omit<Sketch, 'svg'> {
  source: Blob;
  address: string;
}

export const diagrams = drawer<DiagramJob, Sketch, Drawing>({
  start: () => new Worker(new URL('./diagramWorker.ts', import.meta.url), { type: 'module' }),
  limit: 8_000,
  make: ({ svg, ...rest }) => {
    const source = new Blob([svg], { type: 'image/svg+xml' });
    // Kept with it: the browser shows an address it knows at once, without a gap.
    return { ...rest, source, address: URL.createObjectURL(source) };
  },
  most: 60,
  drop: ({ address }) => URL.revokeObjectURL(address),
});
