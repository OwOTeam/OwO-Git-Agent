import type { ReactNode } from 'react';
import { useI18n } from '../i18n';
import { Bar } from './Bar';
import { useFrame } from './frame';
import { Ask } from './panes/Ask';

interface ColumnsProps {
  /** Above both sides. It keeps its place, whatever they show. */
  head?: ReactNode;
  /** Lists and forms. */
  left: ReactNode;
  /** Floats at the bottom of the left side. */
  dock?: ReactNode;
  /** The one thing being looked at. */
  right?: ReactNode;
  rightLabel?: string;
  pageLabel?: string;
  foot?: ReactNode;
  /** Starts the entrance again when something else is shown. */
  rightKey?: string;
}

/** Left: talk or navigate. Right: look. Switching never moves the left side. */
export function Columns({ head, left, dock, right, rightLabel, foot, rightKey, pageLabel }: ColumnsProps) {
  const { asking } = useFrame();
  // A page without a right side moves there while a conversation is open.
  const seen = right || (asking && left);
  return (
    <>
      {head && !asking && <div className="over-both">{head}</div>}
      <main className="left on-white" id="main" role="tabpanel" aria-label={pageLabel} aria-labelledby={pageLabel ? undefined : 'view-title'} tabIndex={-1}>
        {asking ? (
          <Ask />
        ) : (
          <>
            <div className={pageLabel ? 'pane whole' : 'pane scroll stack'}>{left}</div>
            {dock && (
              <Bar height="--dock" className="dock">
                {dock}
              </Bar>
            )}
          </>
        )}
      </main>
      {seen && (
        <section className="right" aria-label={rightLabel ?? pageLabel}>
          <div key={rightKey} className={pageLabel ? 'pane whole' : 'pane scroll stack enter'}>
            {seen}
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

/**
 * One thing over the whole width. A conversation takes the left side, and the
 * page goes on beside it: it is not loaded again, so what is being edited there
 * keeps its cursor and its history.
 */
export function Whole({ label, children }: { label: string; children: ReactNode }) {
  const { t } = useI18n();
  const { asking } = useFrame();
  return (
    <>
      {asking && (
        <section className="left on-white" aria-label={t('assistant.short')}>
          <Ask />
        </section>
      )}
      <main className={asking ? 'right' : 'left on-white'} id="main" role="tabpanel" aria-label={label} tabIndex={-1}>
        <div className="pane whole">{children}</div>
      </main>
    </>
  );
}
