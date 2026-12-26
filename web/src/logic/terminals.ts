import { useCallback, useEffect, useRef, useState } from 'react';
import { api } from '../api/client';
import type { Project, TerminalInfo } from '../api/types';
import { useAction } from './shell';

const FIRST_SIZE = { columns: 100, rows: 24 };

/** The shells of a project. They run in the service, not in this window. */
export function useTerminals(project: Project, onEmpty: () => void) {
  const { busy, run } = useAction();
  const base = `/projects/${project.id}/terminals`;
  const [all, setAll] = useState<TerminalInfo[] | null>(null);
  const [chosen, choose] = useState<string | null>(null);

  const add = useCallback(
    () =>
      run('open', async () => {
        const terminal = await api.post<TerminalInfo>(base, FIRST_SIZE);
        setAll((old) => [...(old ?? []), terminal]);
        choose(terminal.id);
      }),
    [base, run],
  );
  // Whoever opens the panel wants to type, so there is always one.
  useEffect(() => {
    let current = true;
    void run(
      'list',
      async () => {
        const found = await api.get<TerminalInfo[]>(base);
        if (!current) return;
        setAll(found);
        if (!found.length) await add();
      },
      false,
    );
    return () => {
      current = false;
    };
  }, [base, add, run]);

  // A shell that is closed ends, and one that ends is closed: once is enough.
  const closing = useRef(new Set<string>());
  const close = async (id: string) => {
    if (closing.current.has(id)) return;
    closing.current.add(id);
    const closed = await run('close', async () => {
      await api.remove(`${base}/${id}`);
      const rest = (all ?? []).filter((terminal) => terminal.id !== id);
      setAll(rest);
      if (!rest.length) onEmpty();
    });
    if (!closed) closing.current.delete(id);
  };
  const current = all?.find((terminal) => terminal.id === chosen) ?? all?.at(-1);
  return { all: all ?? [], current, choose, add, close, base, busy: busy !== null };
}

/** Sends what is typed in the right order, several keys at once if need be. */
export function typist(path: string, onError: (error: unknown) => void) {
  let waiting = '';
  let sending = false;
  const send = async () => {
    if (sending) return;
    sending = true;
    try {
      while (waiting) {
        const text = waiting;
        waiting = '';
        await api.post(path, { text });
      }
    } catch (error) {
      onError(error);
    } finally {
      sending = false;
    }
  };
  return (text: string) => {
    waiting += text;
    void send();
  };
}
