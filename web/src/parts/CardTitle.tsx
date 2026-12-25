import type { ReactNode } from 'react';

/** The title of a card, and at the end of its line a label that is never cut. */
export function CardTitle({ title, mark }: { title: ReactNode; mark?: ReactNode }) {
  if (!mark) return <h2>{title}</h2>;
  return (
    <div className="card-title">
      <h2>{title}</h2>
      {mark}
    </div>
  );
}
