import { useEffect, useRef, useState } from 'react';
import type { Project, Rewritten } from '../api/types';
import { useShell } from './shell';

/** Lines of a text, and what is around them. */
export interface Selected {
  path: string;
  before: string;
  text: string;
  after: string;
}

/** A selection may begin in the middle of a line. A model needs whole ones. */
export function wholeLines(path: string, text: string, from: number, to: number): Selected {
  const start = text.lastIndexOf('\n', from - 1) + 1;
  // A selection that ends at the beginning of a line does not include it.
  const last = to > from && text[to - 1] === '\n' ? to - 1 : to;
  const line = text.indexOf('\n', last);
  const end = line < 0 ? text.length : line + 1;
  return { path, before: text.slice(0, start), text: text.slice(start, end), after: text.slice(end) };
}

/** Asks a model to change the lines. Nothing is taken over here. */
export function useRewrite(project: Project, selected: Selected) {
  const { assist, fail } = useShell();
  const [wish, setWish] = useState('');
  const [result, setResult] = useState<Rewritten | null>(null);
  const [running, setRunning] = useState(false);
  const controller = useRef<AbortController | null>(null);
  useEffect(() => () => controller.current?.abort(), []);
  const ask = async (words: string) => {
    if (!words.trim() || running) return;
    const current = new AbortController();
    controller.current = current;
    setWish(words);
    setRunning(true);
    setResult(null);
    try {
      const reply = await assist<Rewritten>(project, 'rewrite', { ...selected, wish: words.trim() }, () => {}, current.signal);
      if (reply) setResult(reply);
    } catch (error) {
      fail(error);
    } finally {
      setRunning(false);
    }
  };
  return { wish, setWish, result, running, ask, stop: () => controller.current?.abort() };
}
