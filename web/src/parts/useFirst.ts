import { useMemo, useState } from 'react';

const STEP = 500;

/**
 * The beginning of a list that can have thousands of rows. All of them at once
 * would stop the window for seconds, with every click. `least` rows are always
 * there, for example up to the one that is chosen.
 */
export function useFirst<T>(all: T[], least = 0) {
  const [asked, setCount] = useState(STEP);
  const count = Math.max(asked, least);
  const first = useMemo(() => (all.length <= count ? all : all.slice(0, count)), [all, count]);
  return { first, left: Math.max(0, all.length - count), more: () => setCount(count + STEP) };
}
