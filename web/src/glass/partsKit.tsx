import { TriangleAlert } from 'lucide-react';
import { CardTitle } from '../parts/CardTitle';
import { Gliding } from '../parts/Gliding';
import { iconFor, type Kit } from '../parts/kit';
import { Details } from '../parts/Unfold';
import { Columns, Whole } from './Columns';
import { useFrame } from './frame';
import { Btn, Empty, Field, Icon, IconBtn, Loading, Problem, Seg, Statement } from './kit';
import { Diff, Files, Kind } from './panes/shared';
import { Window } from './Window';

const TONES = {
  good: 'good',
  active: 'on',
  plain: '',
  over: 'over',
  warning: 'bad',
  decide: 'late',
  problem: 'fail',
  open: 'open',
  tag: 'label',
  current: 'current',
} as const;

/** The shared parts in Apple style. */
export const kit: Kit = {
  Button: ({ label, first, ...rest }) => <Btn aria-label={label} data-focus={first || undefined} {...rest} />,
  IconButton: ({ kind, pressed, ...rest }) => <IconBtn className={kind} aria-pressed={pressed} {...rest} />,
  Window,
  Empty,
  Files,
  Kind,
  Diff,
  Field,
  Choice: ({ label, hint, children }) => (
    <div className="choice">
      <strong>{label}</strong>
      {children}
      {hint && <p className="small muted">{hint}</p>}
    </div>
  ),
  Card: ({ title, mark, children }) => (
    <section className="card stack">
      {title && <CardTitle title={title} mark={mark} />}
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
  Disclose: ({ summary, open, onOpen, children }) => (
    <Details className="disclose" inside="stack" open={open} onToggle={(isOpen) => isOpen && onOpen?.()}>
      <summary>{summary}</summary>
      {children}
    </Details>
  ),
  Loading,
  Problem,
  Views: Seg,
  Panes: ({ head, left, right, rightKey, rightLabel, pageLabel }) => {
    const { asking } = useFrame();
    const split = right !== undefined;
    return (
      <Columns head={head} left={split ? <div className="stack hub">{left}</div> : left}
        right={split ? right ?? (asking ? null : <span />) : undefined}
        rightKey={rightKey} rightLabel={rightLabel} pageLabel={pageLabel} />
    );
  },
  Page: Whole,
  useShowRight: () => useFrame().showRight,
  Rows: ({ label, children }) => (
    <Gliding className="rows" aria-label={label}>
      {children}
    </Gliding>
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
    none: 'missing',
    mono: 'mono',
    raw: 'raw',
    row: 'row',
    stack: 'stack',
    menu: 'menu',
    iconLink: 'icon-btn',
  },
};
