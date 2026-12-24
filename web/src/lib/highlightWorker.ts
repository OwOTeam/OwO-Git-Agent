import type { FileDiff } from '../api/types';
import { colourDiff } from './diffColours';
import { highlightLines } from './highlight';

/** Work that would stop the window for a moment is done here, beside it. */
export type Job = { diff: FileDiff } | { text: string; language: string };

addEventListener('message', ({ data }: MessageEvent<{ id: number; job: Job }>) => {
  const { id, job } = data;
  postMessage({ id, result: 'diff' in job ? colourDiff(job.diff) : highlightLines(job.text, job.language) });
});
