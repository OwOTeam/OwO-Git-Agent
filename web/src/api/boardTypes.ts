// What the board shows. See `docs/api/openapi.json`.

export type Stage = 'idea' | 'planned' | 'doing' | 'review' | 'done' | 'archived' | 'dropped';
export type Agent = 'claude' | 'codex';

/** A conversation a card is based on. */
export interface CardSource {
  agent: Agent;
  /** Id of the conversation. */
  talk: string;
  title: string;
  at: string;
  quote: string;
}

export interface Card {
  id: string;
  title: string;
  note: string;
  stage: Stage;
  origin: 'manual' | 'talk' | 'leftover' | 'model' | 'file';
  /** Why it is in its column. `null` for cards of the user. */
  reason: string | null;
  /** What the mark in front of the title says besides the state. */
  labels: string[];
  open_steps: string[];
  sources: CardSource[];
  /** The box in a file of the project, or the whole file if there is no line. */
  file: { path: string; line: number | null; done: number; all: number } | null;
  /** Waits above the columns until the user moves it. */
  unsorted: boolean;
  edited: boolean;
  updated_at: string;
  /** Another card that may be about the same thing. */
  alike: { id: string; title: string; stage: Stage } | null;
  /** Something happened after it was put into the archive. */
  news: boolean;
  /** What it stands for, if it is the card for the old ticks of a file. */
  finished: { title: string; note?: string }[];
}

export interface Board {
  /** Latest first. */
  cards: Card[];
  scanned_at: string | null;
  talks: number;
  overview: { text: string; at: string; left_out: number } | null;
  /** The folder above the project, if conversations were held there. */
  above: { folder: string; talks: number; used: boolean } | null;
  /** Plans and lists in the project, and whether they are read. */
  files: { path: string; used: boolean }[];
}

/** An earlier card, or an earlier request if `card` is `null`. */
export interface Hit {
  card: string | null;
  stage: Stage | null;
  agent: Agent | null;
  title: string;
  quote: string;
  at: string;
}
