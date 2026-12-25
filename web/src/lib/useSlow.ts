import { useEffect, useState } from 'react';

/** True once something takes longer than a moment. What is said about a quick answer would only flicker. */
export function useSlow(waiting: boolean, after = 500): boolean {
  const [slow, setSlow] = useState(false);
  useEffect(() => {
    setSlow(false);
    if (!waiting) return;
    const timer = setTimeout(() => setSlow(true), after);
    return () => {
      clearTimeout(timer);
    };
  }, [waiting, after]);
  return waiting && slow;
}
