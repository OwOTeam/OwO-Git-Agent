import type { ReactNode } from 'react';
import { Bar } from './Bar';
import { useFrame } from './frame';
import { Ask } from './panes/Ask';

interface ColumnsProps {
  /** Lists and forms. */
  left: ReactNode;
  /** Floats at the bottom of the left side. */
  dock?: ReactNode;
  /** The one thing being looked at. */
  right?: ReactNode;
  rightLabel?: string;
  foot?: ReactNode;
  /** Starts the entrance again when something else is shown. */
  rightKey?: string;
}

/** Left: talk or navigate. Right: look. Switching never moves the left side. */
export function Columns({ left, dock, right, rightLabel, foot, rightKey }: ColumnsProps) {
  const { asking } = useFrame();
  return (
    <>
      <main className="left on-white" id="main" role="tabpanel" aria-labelledby="view-title" tabIndex={-1}>
        {asking ? (
          <Ask />
        ) : (
          <>
            <div className="pane scroll stack">{left}</div>
            {dock && (
              <Bar height="--dock" className="dock">
                {dock}
              </Bar>
            )}
          </>
        )}
      </main>
      {right && (
        <section className="right" aria-label={rightLabel}>
          <div key={rightKey} className="pane scroll stack enter">
            {right}
          </div>
          {foot && (
            <Bar height="--foot" className="foot">
              {foot}
            </Bar>
          )}
        </section>
      )}
    </>
  );
}
