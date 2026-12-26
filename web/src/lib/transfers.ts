import type { SyncKind, Transfer, TransferKind } from '../api/transfers';

/** Shorter ones come and go before anybody can read them. */
export const WORTH_SHOWING = 1;
/** Without news for so many seconds, something may be wrong. */
const LATE = 30;
/** Below this, nobody asks which file takes so long. */
const LARGE = 1_000_000;

export type Segment = 'prepare' | 'connect' | 'pack' | 'upload' | 'download' | 'server' | 'finish';

const PUSH: Segment[] = ['prepare', 'pack', 'upload', 'server'];
const FETCH: Segment[] = ['connect', 'pack', 'download', 'finish'];

/** The same for the trial and for what follows it. A project can also fetch while it pushes. */
export const sortOf = ({ kind, project }: Pick<Transfer, 'kind' | 'project'>) => `${kind} ${project}`;

export const uploads = (kind: TransferKind) => kind === 'push' || kind === 'publish' || kind === 'tag';

export const hasSyncButton = (kind: TransferKind): kind is SyncKind =>
  kind === 'fetch' || kind === 'pull' || kind === 'push';

export const segmentsOf = (kind: TransferKind) => (uploads(kind) ? PUSH : FETCH);

/** Which of the four is under way. */
export function segmentAt({ kind, step }: Transfer): number {
  if (step === 'packing') return 1;
  if (step === 'uploading' || step === 'downloading') return 2;
  if (step === 'server' || step === 'asking' || step === 'finishing' || step === 'files') return 3;
  // What comes before a push comes after the download of a pull.
  const local = step === 'rehearsing' || step === 'checking' || step === 'saving';
  return !uploads(kind) && local ? 3 : 0;
}

/** How much of it is done, from 0 to 1. Git does not always say how much there is. */
export const partOf = ({ done, total }: Transfer) => (done !== null && total ? Math.min(done / total, 1) : 0);

/** What the ring on a button draws. */
export interface Reached {
  /** How many of the four are finished. */
  done: number;
  /** How much of the next one, from 0 to 1. */
  part: number;
  /** Nothing has come for a while. */
  late: boolean;
}

export const reached = (one: Transfer): Reached => ({ done: segmentAt(one), part: partOf(one), late: isLate(one) });

export const isRunning = (one: Transfer) => one.end === null;
export const isWorthShowing = (one: Transfer) => isRunning(one) && one.running >= WORTH_SHOWING;

/** A server may think for a while, but data should always come or go. */
export const isLate = (one: Transfer) =>
  isRunning(one) && !one.stopping && one.silent >= LATE && ['connecting', 'uploading', 'downloading'].includes(one.step);

/** Large files make Git and the server silent for a while. That is not worth a warning. */
export const takesLong = (one: Transfer) =>
  isRunning(one) && !one.stopping && one.silent >= LATE && ['hook', 'packing', 'server', 'finishing'].includes(one.step);

/** An upper limit that was wrong is no limit. */
export const atMost = ({ load, bytes }: Transfer) => (load && load.bytes > (bytes ?? 0) ? load.bytes : null);

/** Seconds at most, as long as it goes on like this. */
export function timeLeft(one: Transfer): number | null {
  const all = atMost(one);
  if (one.step !== 'uploading' || all === null || !one.bytes || !one.speed) return null;
  return Math.max(1, Math.round((all - one.bytes) / one.speed));
}

export const largest = ({ load }: Transfer) => (load?.largest && load.largest.bytes >= LARGE ? load.largest : null);

/** The connection was lost, or nothing came for too long. If nothing had come from there, it is another problem. */
export const wasCut = ({ end }: Transfer) =>
  end !== null && end.bytes !== null && (end.error === 'git_network' || end.error === 'git_timeout');
