/** Signatures, tags, keys and the GitHub account. */

export type SignatureKind = 'open_pgp' | 'ssh' | 'x509';

export interface Signature {
  id: string;
  kind: SignatureKind | null;
  state: 'unsigned' | 'good' | 'expired' | 'revoked' | 'bad' | 'unknown';
  signer: string | null;
  key: string | null;
}

/** What GitHub shows next to a commit or tag. */
export interface Verdict {
  id: string;
  verified: boolean;
  reason: string;
}

export interface Tag {
  name: string;
  id: string;
  commit: string;
  annotated: boolean;
  signature: SignatureKind | null;
  date: string;
  subject: string;
}

export interface TagObject {
  name: string;
  id: string;
}

export interface ServerTag extends TagObject {
  commit: string;
  /** First line of the commit. Null if the commit is not here. */
  subject: string | null;
}

/** What is known about the tags on the server. */
export interface ServerTags {
  /** Null if the project has none, or several and none is the main one. */
  remote: string | null;
  tags: ServerTag[];
  /** When the server gave this answer. Null if it never did. */
  checked_at: string | null;
  /** Why it did not answer now. */
  problem: { code: string; detail: string } | null;
}

export interface SigningKey {
  fingerprint: string;
  algorithm: string;
  created_at: string;
  expires_at: string | null;
  users: { name: string; email: string }[];
  usable: boolean;
}

export interface Signing {
  gpg: string | null;
  format: string;
  name: string;
  email: string;
  keys: SigningKey[];
  key: string | null;
  sign_commits: boolean;
  sign_tags: boolean;
  own_settings: boolean;
  ready: boolean;
}

export interface GitHubKey {
  key_id: string;
  verified_emails: string[];
}

export interface GitHubState {
  /** Of the computer the program runs on: `windows`, `macos`, `linux` or another name. */
  system: string;
  gh_installed: boolean;
  account: { login: string; manages_keys: boolean | null } | null;
  source: 'gh' | 'token' | null;
  error: string | null;
  login: { code: string; url: string } | null;
  login_error: string | null;
  keys: GitHubKey[];
}
