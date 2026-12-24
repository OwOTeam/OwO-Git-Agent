import type { Dropped } from '../api/types';

/** Sizes and times of this many files are enough to tell two copies apart. */
const FILES = 40;
const CHILDREN = 300;

/** Dragging a card or a row inside the page is something else. */
export const bringsFiles = (event: DragEvent) => event.dataTransfer?.types.includes('Files') ?? false;

/** Has to be called while the event is handled: afterwards the list is empty. */
export const entriesOf = (event: DragEvent): FileSystemEntry[] =>
  [...(event.dataTransfer?.items ?? [])].flatMap((item) => item.webkitGetAsEntry() ?? []);

const fileOf = (entry: FileSystemFileEntry) => new Promise<File>((resolve, reject) => entry.file(resolve, reject));

async function describeFile(entry: FileSystemEntry): Promise<Dropped> {
  const plain = { name: entry.name, folder: false };
  try {
    const file = await fileOf(entry as FileSystemFileEntry);
    return { ...plain, size: file.size, modified: file.lastModified };
  } catch {
    // Not readable for this user. The name still helps.
    return plain;
  }
}

/** The browser hands out the content of a folder in portions of a hundred. */
async function listFolder(entry: FileSystemDirectoryEntry): Promise<FileSystemEntry[]> {
  const reader = entry.createReader();
  const all: FileSystemEntry[] = [];
  while (all.length < CHILDREN) {
    const part = await new Promise<FileSystemEntry[]>((resolve, reject) => reader.readEntries(resolve, reject));
    if (!part.length) break;
    all.push(...part);
  }
  return all.slice(0, CHILDREN);
}

/** What can be seen from here, so that the service can find it. */
export async function describeEntry(entry: FileSystemEntry): Promise<Dropped> {
  if (!entry.isDirectory) return describeFile(entry);
  const items = await listFolder(entry as FileSystemDirectoryEntry);
  const files = items.filter((item) => item.isFile);
  const known = await Promise.all(files.slice(0, FILES).map(describeFile));
  const others = files.slice(FILES).map((item) => ({ name: item.name, folder: false }));
  const folders = items.filter((item) => item.isDirectory).map((item) => ({ name: item.name, folder: true }));
  return { name: entry.name, folder: true, children: [...known, ...others, ...folders] };
}
