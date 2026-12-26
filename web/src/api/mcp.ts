/** The directory of MCP servers, as the service passes it on. */

export type Runner = 'npx' | 'uvx' | 'docker';
export type Answers = Record<string, string>;

/** Something to fill in. The answer goes back under `id`. */
export interface McpSetting {
  id: string;
  name: string;
  about: string;
  required: boolean;
  secret: boolean;
  default: string;
  /** Empty if anything can be entered. */
  choices: string[];
}

export interface ProgramWay {
  kind: 'program';
  runner: Runner;
  /** Where the package is downloaded from. */
  host: string;
  /** The publisher can change what is behind this version. */
  moving: boolean;
  settings: McpSetting[];
}

export interface AddressWay {
  kind: 'address';
  settings: McpSetting[];
}

export type McpWay = ProgramWay | AddressWay;

export type McpRefusal =
  | 'withdrawn'
  | 'no_version'
  | 'elsewhere_from'
  | 'arguments'
  | 'secret_in_sight'
  | 'bad_name'
  | 'bad_address'
  | 'old_way'
  | 'other_kind'
  | 'nothing';

export interface McpMarketServer {
  /** In the directory. */
  name: string;
  title: string;
  about: string;
  /** The text goes on in the directory. */
  cut: boolean;
  publisher: { kind: 'github' | 'site' | 'unverified'; name: string };
  version: string;
  published: string | null;
  updated: string | null;
  source: string | null;
  website: string | null;
  licence: string | null;
  stars: number | null;
  /** At most one on this computer and one online. */
  ways: McpWay[];
  refusal: McpRefusal | null;
}

export interface McpMarket {
  /** Who is asked. Null if this version has no market. */
  host: string | null;
  agreed: boolean;
  /** Empty if nobody was asked. */
  asked: string;
  translated: boolean;
  servers: McpMarketServer[];
  skipped: number;
  missing: Runner[];
}

export interface McpMarketDetail {
  server: McpMarketServer;
  hash: string;
  missing: Runner[];
}

/** What would run or be contacted, made by the service from what it would keep. */
export interface McpShown {
  /** The whole command or address. What is still missing stands in braces. */
  place: string;
  /** All variables or headers. What somebody typed is covered. */
  with: string[];
}

export interface McpMarketShown extends McpShown {
  /** Goes back with the agreement, so that nothing else is kept than this. */
  seen: string;
}

export interface McpMarketUpdate extends McpMarketDetail {
  now: McpShown;
  /** If the new version cannot be used here. */
  refusal: McpRefusal | null;
}

export interface McpUpdateShown extends McpMarketShown {
  /** Only what has no answer yet. */
  settings: McpSetting[];
  /** Another server than now, which does not get the old key. */
  elsewhere: string | null;
}

/** Where a server came from. Null for one that was added by hand. */
export interface McpOrigin {
  name: string;
  version: string;
  /** It has worked once. */
  ran: boolean;
  /** Its variables or headers, as in `McpShown`. */
  with: string[];
  news: { kind: 'newer'; version: string } | { kind: 'withdrawn' | 'gone' | 'unknown' } | null;
  /** Projects without cloud models that may use it. */
  projects: string[];
  fields: { name: string; filled: boolean }[];
}
