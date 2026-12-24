import { useEffect, useMemo, useRef, useState, type ReactNode } from 'react';
import type { FileDiff } from '../api/types';
import { useI18n } from '../i18n';
import type { DiffColours } from '../lib/diffColours';
import type { Piece } from '../lib/highlight';
import type { Job } from '../lib/highlightWorker';
import { later } from '../lib/later';
import { useKit } from '../parts/kit';

const load = async () => ({
  ...(await import('../lib/highlight')),
  ...(await import('../lib/diffColours')),
  ...(await import('../lib/codeBlocks')),
});
type Highlighter = Awaited<ReturnType<typeof load>>;
let ready: Highlighter | undefined;

/** It knows many languages, so it arrives with the first code that is shown. Until then the code is plain. */
export function useHighlighter(wanted = true): Highlighter | undefined {
  const [highlighter, setHighlighter] = useState(ready);
  useEffect(() => {
    if (highlighter || !wanted) return;
    void later(load).then(
      (loaded) => {
        ready = loaded;
        setHighlighter(loaded);
      },
      // The code stays plain. Whatever is shown next asks again.
      () => undefined,
    );
  }, [highlighter, wanted]);
  return highlighter;
}

/** Code in the colours of its language. */
export function Pieces({ pieces }: { pieces: Piece[] }) {
  return pieces.map((piece, at) =>
    piece.kind ? (
      <span key={at} className={`code-${piece.kind}`}>
        {piece.text}
      </span>
    ) : (
      piece.text
    ),
  );
}

/** Says why there are no colours, where one would expect them. */
export function PlainNote() {
  const { t } = useI18n();
  const { names } = useKit();
  return <p className={`${names.muted} code-note`}>{t('code.too_long')}</p>;
}

/** What is shorter is coloured at once, so that it never flickers. */
const SHORT = 40_000;
/** While somebody types, every letter colours the whole text again. */
export const WHILE_TYPING = 60_000;

let worker: Worker | undefined;
let count = 0;
/** How often it did not even load, one time after another. */
let missed = 0;
const waiting = new Map<number, { job: Job; resolve: (result: unknown) => void }>();

function start(): Worker {
  const started = new Worker(new URL('../lib/highlightWorker.ts', import.meta.url), { type: 'module' });
  started.addEventListener('message', ({ data }) => {
    missed = 0;
    waiting.get(data.id)?.resolve(data.result);
    waiting.delete(data.id);
  });
  started.addEventListener('error', (event) => {
    // A mistake while it works has a message. Without one, it did not load.
    if (event instanceof ErrorEvent) return;
    started.terminate();
    worker = undefined;
    if (++missed <= 3) setTimeout(resume, 400 * missed);
  });
  return started;
}

/** Hands everything that is still open to a new one. */
function resume() {
  if (worker || !waiting.size) return;
  worker = start();
  for (const [id, { job }] of waiting) worker.postMessage({ id, job });
}

function inBackground<Result>(job: Job): Promise<Result> {
  const id = ++count;
  return new Promise((resolve) => {
    waiting.set(id, { job, resolve: resolve as (result: unknown) => void });
    if (worker) worker.postMessage({ id, job });
    else resume();
  });
}

/** `now` for short texts; for long ones the result of `job`, as soon as it is there. */
function useResult<Result>(now: Result | undefined, job: Job | undefined): Result | undefined {
  const [done, setDone] = useState<{ job: Job; result: Result }>();
  useEffect(() => {
    if (!job) return;
    let current = true;
    void inBackground<Result>(job).then((result) => current && setDone({ job, result }));
    return () => {
      current = false;
    };
  }, [job]);
  return job ? (done?.job === job ? done.result : undefined) : now;
}

/** Every line of a text on its own. Undefined while loading, and where there are no colours. */
export function useCodeLines(text: string, path: string, most?: number) {
  const highlighter = useHighlighter();
  const { now, job, plain } = useMemo(() => {
    const language = highlighter?.languageOf(path);
    if (!highlighter || !language) return { plain: false };
    if (highlighter.tooLong(text, most)) return { plain: true };
    // Whoever types cannot wait for the letters.
    if (text.length < SHORT || most) return { now: highlighter.highlightLines(text, language), plain: false };
    return { job: { text, language }, plain: false };
  }, [highlighter, text, path, most]);
  return { lines: useResult<Piece[][]>(now, job), plain };
}

/** A whole text. The name of the file tells the language. */
export function Code({ text, path, most }: { text: string; path: string; most?: number }) {
  const { lines } = useCodeLines(text, path, most);
  if (!lines) return text;
  return lines.map((pieces, at) => (
    <span key={at}>
      {at > 0 && '\n'}
      <Pieces pieces={pieces} />
    </span>
  ));
}

/** The colours of a difference: `colours?.[hunk]?.[line]`. */
export function useDiffColours(diff: FileDiff) {
  const highlighter = useHighlighter();
  const { now, job } = useMemo(() => {
    if (!highlighter?.languageOf(diff.path)) return {};
    const text = highlighter.diffText(diff);
    // Known at once. Waiting for it would show the note a moment too late.
    if (highlighter.tooLong(text)) return { now: 'too_long' as const };
    return text.length < SHORT ? { now: highlighter.colourDiff(diff) } : { job: { diff } };
  }, [highlighter, diff]);
  const result = useResult<DiffColours | 'too_long' | null>(now, job);
  return result === 'too_long' ? { colours: undefined, plain: true } : { colours: result ?? undefined, plain: false };
}

const TOGETHER = 200;

/**
 * The lines of a table. They get their colours when they come near: thousands
 * of coloured words at once would be felt while scrolling.
 */
export function CodeRows<Line>({
  lines,
  row,
}: {
  lines: Line[];
  row: (line: Line, index: number, near: boolean) => ReactNode;
}) {
  return Array.from({ length: Math.ceil(lines.length / TOGETHER) }, (_, part) => (
    <RowsPart key={part} always={lines.length <= TOGETHER}>
      {(near) =>
        lines.slice(part * TOGETHER, (part + 1) * TOGETHER).map((line, at) => row(line, part * TOGETHER + at, near))
      }
    </RowsPart>
  ));
}

function RowsPart({ always, children }: { always: boolean; children: (near: boolean) => ReactNode }) {
  const box = useRef<HTMLTableSectionElement>(null);
  const [near, setNear] = useState(always);
  useEffect(() => {
    if (near) return;
    // Newer than the types: the distance also counts inside areas that scroll.
    const options = { rootMargin: '1200px', scrollMargin: '1200px' } as IntersectionObserverInit;
    const watch = new IntersectionObserver(
      (entries) => entries.some((entry) => entry.isIntersecting) && setNear(true),
      options,
    );
    watch.observe(box.current!);
    return () => watch.disconnect();
  }, [near]);
  return <tbody ref={box}>{children(near)}</tbody>;
}

/** The note about missing colours, for places that show a text in several parts. */
export function CodeLimit({ text, path, most }: { text: string; path: string; most?: number }) {
  return useCodeLines(text, path, most).plain ? <PlainNote /> : null;
}
