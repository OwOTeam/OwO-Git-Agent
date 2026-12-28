import type { RequestEnding } from './requests';
import type { GitOperation } from './types';

/** Agents outside of this program that use its tools. */
export interface Visits {
  /** Every use of a tool is refused. */
  paused: boolean;
  /** Whether the window says that somebody is here. */
  shown: boolean;
  /** Who may not ask for a Git command any more, and where. */
  stopped: Stopped[];
  /** The latest first. */
  visits: Visit[];
}

/** An agent in one project, known only by the name it gives itself. */
export interface Stopped {
  /** Id of the project. */
  project: string;
  project_name: string;
  name: string | null;
}

/** A folder that belonged to no project, and what can be done about it now. */
export interface Elsewhere {
  folder: string;
  place: 'not_listed' | 'listed' | 'no_repository';
}

export interface Visitor {
  /** One conversation of an agent. */
  connection: string;
  /** What the agent calls itself. Nobody has checked it. */
  name: string | null;
}

/** The same thing done once or several times in a row. */
export interface Visit extends Visitor {
  id: number;
  project: string | null;
  /** The folder it was in, if that belonged to no project. */
  elsewhere: Elsewhere | null;
  /** Null for a tool that does not exist. */
  tool: string | null;
  /** Name of the error with which it was turned away. */
  refused: string | null;
  /** Only for a request to change something with Git, and how it stands. */
  operation: GitOperation | null;
  ended: RequestEnding | null;
  /** Why it ended like that, if the user has to do something about it. In the words of the error. */
  why: string | null;
  count: number;
  failed: number;
  /** It is happening, or was a moment ago. */
  now: boolean;
  first: string;
  last: string;
}
