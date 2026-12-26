const KEY = 'owo-last-version';

const parts = (version: string) => version.split('.').map(Number);

export function isNewer(version: string, than: string): boolean {
  const [one, other] = [parts(version), parts(than)];
  const at = one.findIndex((part, index) => part !== other[index]);
  return at >= 0 && one[at]! > (other[at] ?? 0);
}

/** Whether the program was open here before. Another browser of the same user does not know. */
export const wasHere = () => localStorage.getItem(KEY) !== null;

/** Whether this window had an older version before. Not the first time, because then nothing is new. */
export function wasOlder(version: string): boolean {
  const last = localStorage.getItem(KEY);
  return last !== null && isNewer(version, last);
}

export function rememberVersion(version: string) {
  try {
    localStorage.setItem(KEY, version);
  } catch {
    // Full. Then it tells about the update once more, which is better than nothing working.
  }
}
