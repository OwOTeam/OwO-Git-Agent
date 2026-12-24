import { TriangleAlert } from 'lucide-react';
import type { Kit } from '../parts/kit';
import { Btn, Field, Icon, Loading, Problem, Seg } from './kit';

const TONES = { good: 'good', active: 'ok', plain: '', warning: 'bad', problem: 'fail' } as const;

/** The shared parts in Apple style. */
export const kit: Kit = {
  Button: ({ label, ...rest }) => <Btn aria-label={label} {...rest} />,
  Field,
  Choice: ({ label, hint, children }) => (
    <div className="choice">
      <strong>{label}</strong>
      {children}
      {hint && <p className="small muted">{hint}</p>}
    </div>
  ),
  Card: ({ title, children }) => (
    <section className="card stack">
      {title && <h2>{title}</h2>}
      {children}
    </section>
  ),
  Tag: ({ tone = 'plain', icon, title, children }) => (
    <span className={`tag ${TONES[tone]}`} title={title}>
      {icon && <Icon of={icon} />}
      {children}
    </span>
  ),
  Note: ({ children }) => (
    <div className="note">
      <Icon of={TriangleAlert} />
      <div>
        <p>{children}</p>
      </div>
    </div>
  ),
  Disclose: ({ summary, onOpen, children }) => (
    <details className="disclose" onToggle={(event) => event.currentTarget.open && onOpen?.()}>
      <summary>{summary}</summary>
      <div className="stack">{children}</div>
    </details>
  ),
  Loading,
  Problem,
  Views: Seg,
  names: {
    input: 'inp',
    check: 'pick',
    muted: 'small muted',
    mono: 'mono',
    raw: 'raw',
    row: 'row',
    stack: 'stack',
  },
};
