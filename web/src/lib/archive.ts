import type { ArchiveEntry } from '../api/types';

export interface ArchiveRow {
  path: string;
  /** `unknown` where only the password would tell. */
  type: 'same' | 'changed' | 'added' | 'removed' | 'moved' | 'unknown';
  before: ArchiveEntry | null;
  after: ArchiveEntry | null;
}

/** Files, and folders with nothing in them: all others show in the paths. */
export function worthListing(entries: ArchiveEntry[]): ArchiveEntry[] {
  const used = new Set<string>();
  for (const { path } of entries) {
    for (let at = path.lastIndexOf('/'); at > 0; at = path.lastIndexOf('/', at - 1)) used.add(path.slice(0, at));
  }
  return entries.filter((entry) => !entry.folder || !used.has(entry.path));
}

function compare(before: ArchiveEntry, after: ArchiveEntry): ArchiveRow['type'] {
  if (before.folder !== after.folder || before.size !== after.size) return 'changed';
  if (before.checksum === null || after.checksum === null) return 'unknown';
  return before.checksum === after.checksum ? 'same' : 'changed';
}

/** What is in two versions of an archive, by path. What only moved is one row. */
export function compareArchives(old: ArchiveEntry[], fresh: ArchiveEntry[]): ArchiveRow[] {
  // The last one counts: files are replaced by adding them again.
  const [left, right] = [old, fresh].map(
    (entries) => new Map(worthListing(entries).map((entry) => [entry.path, entry])),
  );
  const rows: ArchiveRow[] = [];
  /** Files that are gone, by what is in them. */
  const gone = new Map<string, ArchiveEntry[]>();
  const content = (entry: ArchiveEntry) => (entry.size && entry.checksum ? `${entry.checksum}:${entry.size}` : null);
  for (const [path, before] of left!) {
    const after = right!.get(path);
    if (after) rows.push({ path, type: compare(before, after), before, after });
    else gone.set(content(before) ?? `:${path}`, [...(gone.get(content(before) ?? `:${path}`) ?? []), before]);
  }
  for (const [path, after] of right!) {
    if (left!.has(path)) continue;
    const before = gone.get(content(after) ?? '')?.shift() ?? null;
    rows.push({ path, type: before ? 'moved' : 'added', before, after });
  }
  for (const before of [...gone.values()].flat())
    rows.push({ path: before.path, type: 'removed', before, after: null });
  return rows.sort((one, two) => (one.path < two.path ? -1 : one.path > two.path ? 1 : 0));
}
