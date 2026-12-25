const parts = (path: string) => path.split(/[\\/]/).filter(Boolean);

/**
 * Where something called like the last part of `path` lies in `place`. If
 * `place` is called like that itself, it is meant already.
 */
export function inFolder(place: string, path: string): string {
  const name = parts(path).at(-1);
  if (!name || parts(place).at(-1) === name) return place;
  // Paths of Windows have no slash, and other systems nearly never a backslash.
  const between = /[\\/]$/.test(place) ? '' : /^[a-z]:|^\\\\/i.test(place) ? '\\' : '/';
  return `${place}${between}${name}`;
}
