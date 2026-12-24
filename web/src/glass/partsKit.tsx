import { TriangleAlert } from 'lucide-react';
import { iconFor, type Kit } from '../parts/kit';
import { Columns } from './Columns';
import { useFrame } from './frame';
import { Btn, Empty, Field, Icon, IconBtn, Loading, Problem, Seg, Statement } from './kit';
import { Diff, Files } from './panes/shared';
import { Window } from './Window';

const TONES = {
  good: 'good',
  active: 'on',
  plain: '',
  over: 'over',
  warning: 'bad',
  problem: 'fail',
  open: 'open',
  tag: 'label',
  current: 'current',
} as const;

/** The shared parts in Apple style. */
export const kit: Kit = {
  Button: ({ label, ...rest }) => <Btn aria-label={label} {...rest} />,
  IconButton: ({ icon, busy, disabled, ...rest }) => (
    <IconBtn icon={icon} disabled={disabled || busy} aria-busy={busy || undefined} {...rest} />
  ),
  Window,
  Empty,
  Files,
  Diff,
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
  Tag: ({ tone = 'plain', icon, title, children }) => {
    const picture = iconFor(tone, icon);
    return (
      <span className={`tag ${TONES[tone]}`} title={title}>
        {picture && <Icon of={picture} />}
        {children}
      </span>
    );
  },
  Claim: ({ children }) => <Statement from="inf">{children}</Statement>,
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
  Panes: ({ left, right, rightKey, rightLabel }) => (
    <Columns left={<div className="stack hub">{left}</div>} right={right ?? <span />} rightKey={rightKey} rightLabel={rightLabel} />
  ),
  Page: ({ label, children }) => (
    <main className="left on-white" id="main" role="tabpanel" aria-label={label} tabIndex={-1}>
      <div className="pane whole">{children}</div>
    </main>
  ),
  useShowRight: () => useFrame().showRight,
  Rows: ({ label, children }) => (
    <ul className="rows" aria-label={label}>
      {children}
    </ul>
  ),
  Row: ({ current, onOpen, title, marks, note }) => (
    <li>
      <button type="button" className="pickrow" aria-current={current || undefined} onClick={onOpen}>
        <span className="two">
          <span className="top-line ends">
            <span className="name">{title}</span>
            {marks}
          </span>
          {note && <span className="small muted">{note}</span>}
        </span>
      </button>
    </li>
  ),
  names: {
    input: 'inp',
    check: 'pick',
    muted: 'small muted',
    mono: 'mono',
    raw: 'raw',
    row: 'row',
    stack: 'stack',
    menu: 'menu',
    iconLink: 'icon-btn',
  },
};
