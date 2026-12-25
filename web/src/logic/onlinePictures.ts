import { api } from '../api/client';
import { allSaved } from '../lib/inTurn';
import { useShell } from './shell';

/** Gets a picture from the internet. Fails if it is not to be had. */
export type LoadOnline = (address: string, signal: AbortSignal) => Promise<Blob>;

/**
 * The browser keeps only six connections to the service. Websites that do not
 * answer must not take them all, or nothing else would work.
 */
const AT_ONCE = 3;
let running = 0;
const waiting: (() => void)[] = [];

const load: LoadOnline = async (address, signal) => {
  while (running >= AT_ONCE) await new Promise<void>((resolve) => waiting.push(resolve));
  running++;
  try {
    // Right after the user has switched this on, the service still refuses.
    await allSaved();
    // The page of the text may be closed by now.
    signal.throwIfAborted();
    return await api.blob('/online-picture', { address }, signal);
  } finally {
    running--;
    waiting.shift()?.();
  }
};

/**
 * For texts of a project: files, its wiki and its page on GitHub. Undefined
 * unless the user wants it. Never for answers of a model: it could hide what it
 * read in the address of a picture.
 */
export function useOnlinePictures(): LoadOnline | undefined {
  return useShell().settings.online_pictures ? load : undefined;
}
