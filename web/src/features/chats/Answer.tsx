import { lazy, Suspense } from 'react';

// Reading Markdown takes two libraries. Nobody needs them before an answer.
const Prose = lazy(() => import('../preview/Prose').then((part) => ({ default: part.Prose })));

/** What a model wrote, with headings, lists and code instead of signs. */
export function Answer({ text }: { text: string }) {
  return (
    <Suspense fallback={<p className="answer-plain">{text}</p>}>
      <div className="answer">
        <Prose text={text} />
      </div>
    </Suspense>
  );
}
