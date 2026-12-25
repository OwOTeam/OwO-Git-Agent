import type { ServerTag, ServerTags, Tag } from '../api/types';

/** `different`: both sides have a tag of this name, but not the same one. */
export const TAG_STATES = ['same', 'here', 'there', 'different', 'unknown'] as const;
export type TagState = (typeof TAG_STATES)[number];

/** One name, wherever it is. */
export interface TagRow {
  name: string;
  /** Null without a remote, and until the server has been asked. */
  state: TagState | null;
  here: Tag | null;
  there: ServerTag | null;
}

const newestFirst = new Intl.Collator('en', { numeric: true });

/** The tags of this computer in their order, and then those that only the server has. */
export function compareTags(here: Tag[], server: ServerTags | undefined): TagRow[] {
  const there = new Map((server?.tags ?? []).map((tag) => [tag.name, tag]));
  const asked = server !== undefined && server.remote !== null;
  const stateOf = (tag: Tag): TagState | null => {
    if (!asked) return null;
    if (server.checked_at === null) return 'unknown';
    const other = there.get(tag.name);
    if (!other) return 'here';
    return other.id === tag.id ? 'same' : 'different';
  };
  const known = new Set(here.map((tag) => tag.name));
  const missing = [...there.values()].filter((tag) => !known.has(tag.name));
  missing.sort((one, two) => newestFirst.compare(two.name, one.name));
  return [
    ...here.map((tag) => ({ name: tag.name, state: stateOf(tag), here: tag, there: there.get(tag.name) ?? null })),
    ...missing.map((tag) => ({ name: tag.name, state: 'there' as const, here: null, there: tag })),
  ];
}

export function countTags(rows: TagRow[]): Record<TagState, number> {
  const counts = { same: 0, here: 0, there: 0, different: 0, unknown: 0 };
  for (const { state } of rows) if (state) counts[state] += 1;
  return counts;
}
