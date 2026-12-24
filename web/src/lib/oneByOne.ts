/** Shows one thing at a time. What comes meanwhile waits for its turn. */
export function oneByOne<T>(show: (first: T | null) => void) {
  const line: T[] = [];
  return {
    add(item: T) {
      line.push(item);
      if (line.length === 1) show(item);
    },
    done(item: T) {
      const at = line.indexOf(item);
      if (at < 0) return;
      line.splice(at, 1);
      if (at === 0) show(line[0] ?? null);
    },
  };
}
