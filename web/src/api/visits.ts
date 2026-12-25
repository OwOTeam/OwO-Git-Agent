/** Agents outside of this program that use its tools. */
export interface Visits {
  /** Every use of a tool is refused. */
  paused: boolean;
  /** Whether the window says that somebody is here. */
  shown: boolean;
  /** The latest first. */
  visits: Visit[];
}

/** The same thing done once or several times in a row. */
export interface Visit {
  id: number;
  /** One conversation of an agent. */
  connection: string;
  /** What the agent calls itself. Nobody has checked it. */
  name: string | null;
  project: string | null;
  /** Null for a tool that does not exist. */
  tool: string | null;
  /** Name of the error with which it was turned away. */
  refused: string | null;
  count: number;
  failed: number;
  /** It is happening, or was a moment ago. */
  now: boolean;
  first: string;
  last: string;
}
