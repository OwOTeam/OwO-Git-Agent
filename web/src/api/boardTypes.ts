// What the board shows. See `docs/api/openapi.json`.

import type { FileDiff } from './types';

export type Stage = 'idea' | 'planned' | 'doing' | 'review' | 'done' | 'archived' | 'dropped';
export type Agent = 'claude' | 'codex';
/** How important something is: as many exclamation marks. */
export type Weight = 0 | 1 | 2 | 3;
/** By importance, by hand, as a model proposed it, latest first, or as they came. */
export type BoardRule = 'weight' | 'mine' | 'suggested' | 'recent' | 'first';

/** A conversation a card is based on. */
export interface CardSource {
  agent: Agent;
  /** Id of the conversation. */
  talk: string;
  title: string;
  at: string;
  quote: string;
}

/** A conversation that a card comes from or was given to. */
export interface CardWorker {
  agent: Agent;
  /** `null` until the agent has begun it. */
  talk: string | null;
  /** The task of this program that it belongs to. */
  task: string | null;
  title: string;
  /** `null` if the conversation does not say. */
  model: string | null;
  at: string;
  /** The card was given to it, so that can be taken back. */
  claimed: boolean;
}

/** A conversation of the project, as it was last read. */
export interface KnownTalk {
  agent: Agent;
  talk: string;
  title: string;
  /** Missing if the conversation does not say. */
  model?: string;
  at: string;
}

/** A line of a file as the user saw it. It goes back with whatever writes there. */
export interface SeenLine {
  path: string;
  /** Stands for the whole file. */
  file: string;
  line: number;
  text: string;
  /** No other line of the file had the same words. */
  alone: boolean;
}

export interface Card {
  id: string;
  /** Of the board on which it has this id, see `lib/numbering.ts`. */
  numbering: number;
  title: string;
  note: string;
  stage: Stage;
  origin: 'manual' | 'talk' | 'leftover' | 'model' | 'file';
  /** Why it is in its column. `null` for cards of the user. */
  reason: string | null;
  /** From the mark in front of the title or by hand. `!!api` is more important than `api`. */
  labels: string[];
  open_steps: string[];
  sources: CardSource[];
  /** The box in a file of the project, or the whole file if there is no line. */
  file: { path: string; line: number | null; done: number; all: number } | null;
  /** The line that it stands for. For a plan, that is its heading. */
  line: SeenLine | null;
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
  weight: Weight;
  /** The same as the user chose it. `null` follows the marks. */
  own_weight: Weight | null;
  /** Its words are not those of the rules any more. */
  renamed: boolean;
  /** Why a model would do it at this point. */
  advice: string | null;
  /** The latest first. */
  workers: CardWorker[];
  /** The conversation that began with a copy of the one of this card, and went its own way. */
  fork: CardSource | null;
}

/** What writing labels into the line of a card changes. */
export interface LabelChange {
  /** The line as it is now. */
  line: SeenLine;
  new: string;
}

export interface WrittenLine {
  board: Board;
  /** The line from then on, to take the change back. */
  line: SeenLine;
}

/** A card whose conversation contains the words of a search. */
export interface Mention {
  card: string;
  quote: string;
}

export interface Board {
  /** In the order the user chose. */
  cards: Card[];
  scanned_at: string | null;
  talks: number;
  overview: { text: string; at: string; left_out: number } | null;
  /** The folder above the project, if conversations were held there. */
  above: { folder: string; talks: number; used: boolean } | null;
  /** Plans and lists in the project, and whether they are read. */
  files: { path: string; used: boolean }[];
  /** `mine` holds the ids in the order of the user. */
  order: { rule: BoardRule; mine: string[]; suggested_at: string | null };
  /** Conversations that came to nothing, newest first. */
  trash: Trashed[];
  /** Those that came there since the user was told, and the size of their files. */
  trash_news: { talks: string[]; bytes: number };
  /** Those that the user had put there, and that somebody went on with. Empty once the user has heard of it. */
  returned: CardSource[];
  /** Cards of lines that are only on other branches. They are not on the board now. */
  away: { branch: string; path: string; count: number }[];
  /** Grows when cards get other ids, and only then. */
  numbering: number;
  /** The ids that mean another card since the number before. `null` if nobody knows which one. */
  moved: Record<string, string | null>;
  /** The file of this program with the board. */
  kept_in: string;
}

/** Something new or cards of this program, for a to-do list of the project. */
export interface TaskWish {
  /** `null` takes the first list there is. */
  path: string | null;
  title?: string;
  stage: Stage;
  cards?: string[];
  /** Those that become one with the line that says the same. */
  merge?: string[];
  /** `seen` of the plan that the user looked at. Without it, nothing is written. */
  seen?: string;
}

/** What writing them would change. */
export interface TaskPlan {
  /** The lists there are, or where one can be created. */
  places: { path: string; exists: boolean; used: boolean }[];
  path: string;
  branch: string | null;
  line: number;
  /** The heading above it. */
  under: string;
  lines: string[];
  /** What the list has already. `card` is `null` for the new one. */
  same: { card: string | null; there: string; line: number; title: string; loses_note: boolean }[];
  /** Stands for the file as it is now. */
  seen: string;
  /** What else is not committed in the file. */
  pending: FileDiff[];
  /** Why the file cannot be committed now. */
  hinder: 'operation' | 'detached' | 'ignored' | null;
}

export interface WrittenTasks {
  board: Board;
  path: string;
  branch: string | null;
  cards: string[];
}

/** Who can read what is pushed. */
export type Readers = 'local' | 'private' | 'unknown' | 'public';

/** A conversation that has no card: nobody answered it, a newer one took its place, or the user put it there (`moved`). */
export interface Trashed {
  agent: Agent;
  talk: string;
  title: string;
  /** How it begins. */
  opening: string;
  cause: 'limit' | 'login' | 'failed' | 'interrupted' | 'command' | 'unanswered' | 'copy' | 'resent' | 'moved';
  /** Id of the conversation that took its place. */
  newer?: string;
  at: string;
  /** Of all its files. */
  bytes: number;
  /** The oldest first. `talk` is the id of the newest. */
  files: { talk: string; bytes: number }[];
  /** The one that took its place was deleted, so this is the last one with these words. */
  alone: boolean;
}

/** A conversation that is put away for good: in the desktop app of Claude, or by the user here. */
export interface ArchivedTalk {
  agent: Agent;
  talk: string;
  title: string;
  /** How it begins. */
  opening: string;
  at: string;
  by: 'app' | 'user';
}

/** What deleting a conversation does, or did. */
export interface Removal {
  talk: string;
  bytes: number;
  /** How many files the conversation has. All of them go, or none. */
  pieces: number;
  /** Why it stays. */
  refused: 'running' | 'wanted' | 'changed' | 'elsewhere' | 'failed' | 'partly' | 'gone' | null;
  protection?: 'open' | 'recent' | 'unknown' | 'archived' | 'task';
  /** Attached files stay, because another conversation uses them. */
  files_stay: boolean;
  /** These branched off from it, and what came before that is nowhere else. */
  beginning_of: CardSource[];
}

/** Other words for a card, proposed by a model or agreed to by the user. */
export interface CardName {
  card: string;
  title: string;
  note: string;
}

/** What asking a model for titles would send, and about what it costs. */
export interface NamingCost {
  provider: string;
  model: string;
  /** Runs on this computer or in the own network. */
  local: boolean;
  /** Paid by a subscription. */
  plan: boolean;
  cards: number;
  characters: number;
  /** Billionths of a dollar. `null` if the price is not known. */
  cost: number | null;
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
