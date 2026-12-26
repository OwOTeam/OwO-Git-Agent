export type SyncKind = 'fetch' | 'pull' | 'push';

/** Automatic fetching is not among these operations. */
export type TransferKind = SyncKind | 'publish' | 'tag' | 'wiki' | 'submodule';

/** `server`: everything is there, and the server works on it. `finishing`: everything is here, and Git puts it in
    order. `hook`: a check of the project looks at a push, or it is still connecting. `asking`: it was cut off, and the server is asked what has arrived. */
export type TransferStep =
  | 'waiting' | 'rehearsing' | 'checking' | 'saving' | 'connecting' | 'hook' | 'packing' | 'uploading' | 'downloading'
  | 'server' | 'finishing' | 'files' | 'asking';

/** All times are lengths in seconds. */
export interface Transfer {
  id: number;
  /** The project, or a further folder of one. */
  project: string;
  kind: TransferKind;
  /** Only the trial before the question. It disappears when it goes well. */
  rehearsal: boolean;
  step: TransferStep;
  /** Objects of this step. */
  done: number | null;
  /** Null if Git does not say it. */
  total: number | null;
  /** So far, also after everything was sent. */
  bytes: number | null;
  /** Bytes in a second. */
  speed: number | null;
  /** What a push has to send at most. An estimate. */
  load: TransferLoad | null;
  remote: TransferRemote | null;
  /** One-based position in a submodule update. */
  item?: { number: number; count: number };
  running: number;
  /** Since the last sign of life. */
  silent: number;
  can_stop: boolean;
  /** The user has stopped it, and it is just ending. */
  stopping: boolean;
  /** What has ended stays for a minute. */
  end: TransferEnd | null;
}

export interface TransferLoad {
  bytes: number;
  commits: number;
  files: number;
  largest: { path: string; bytes: number } | null;
}

/** Several remotes are asked one after the other. */
export interface TransferRemote {
  name: string;
  github: boolean;
  number: number;
  count: number;
}

export interface TransferEnd {
  /** `arrived`: it was cut off, but the server had everything already. `unknown`: it was cut off, and nobody knows. */
  outcome: 'done' | 'arrived' | 'stopped' | 'failed' | 'unknown';
  ago: number;
  /** Name of the error, without its number. */
  error: string | null;
  /** In the words of Git. */
  detail: string;
  /** Only from or to the remote at which it ended early. */
  bytes: number | null;
  /** Fetch remotes, tag batches, or submodules that finished successfully. */
  updated: number;
}
