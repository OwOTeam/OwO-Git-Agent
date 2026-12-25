import { useState } from 'react';

/** What somebody unfolded (`true`) or folded (`false`). Everything else is as the view likes it. */
export type Folds = Record<string, boolean>;

export interface FoldState {
  folds: Folds;
  change: (more: Folds) => void;
}

/** Remembered in the browser. The key must stay the same for one component. */
export function useFolds(key: string): FoldState {
  const [folds, setFolds] = useState(() => JSON.parse(localStorage.getItem(key) ?? '{}') as Folds);
  const change = (more: Folds) => {
    const next = { ...folds, ...more };
    setFolds(next);
    try {
      localStorage.setItem(key, JSON.stringify(next));
    } catch {
      // The browser has no room left. Until this view closes, it is known anyway.
    }
  };
  return { folds, change };
}
