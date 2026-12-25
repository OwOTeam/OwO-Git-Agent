import { drawDiagram, type DiagramJob } from './diagram';
import type { Flaw } from './flaw';

addEventListener('message', ({ data }: MessageEvent<DiagramJob>) => {
  // A mistake of the library itself. There is nothing the reader could change.
  const failed = (): Flaw => ({ reason: 'wrong' });
  void drawDiagram(data).catch(failed).then((result) => postMessage(result));
});
postMessage('ready');
