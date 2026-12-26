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
  /** The whole command. What is not filled in yet stands in braces. */
  line: string;
  /** Where the package is downloaded from. */
  host: string;
  /** The publisher can change what is behind this version. */
  moving: boolean;
  settings: McpSetting[];
  /** Set by the entry, such as `NODE_ENV=production`. */
  fixed: string[];
}

export interface AddressWay {
  kind: 'address';
  url: string;
  settings: McpSetting[];
  fixed: string[];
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

export interface McpMarketUpdate extends McpMarketDetail {
  now: string;
  then: string | null;
  refusal: McpRefusal | null;
  /** Only what has no answer yet. */
  settings: McpSetting[];
}

/** Where a server came from. Null for one that was added by hand. */
export interface McpOrigin {
  name: string;
  version: string;
  /** It has worked once. */
  ran: boolean;
  news: { kind: 'newer'; version: string } | { kind: 'withdrawn' | 'gone' } | null;
  /** Projects without cloud models that may use it. */
  projects: string[];
  fields: { name: string; filled: boolean }[];
}
