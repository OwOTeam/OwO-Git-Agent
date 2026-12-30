import { Info } from 'lucide-react';
import { CardTitle } from '../parts/CardTitle';
import { Gliding } from '../parts/Gliding';
import { iconFor, type Kit } from '../parts/kit';
import { Details } from '../parts/Unfold';
import { useBrings } from '../parts/useBrings';
import { DiffView } from './components/DiffView';
import { FileList, Kind } from './components/FileList';
import { Badge, Button, Claim, Dialog, Empty, Field, IconButton, Loading, Problem } from './components/ui';

const TONES = {
  good: 'success',
  active: 'primary',
  plain: 'plain',
  over: 'over',
  warning: 'warning',
  decide: 'warning',
  problem: 'danger',
  open: 'plain',
  tag: 'tag',
  current: 'current',
} as const;

/** The shared parts in OwO style. */
export const kit: Kit = {
  Button: ({ kind, label, first, ...rest }) => (
    <Button tone={kind ?? 'plain'} aria-label={label} data-focus={first || undefined} {...rest} />
  ),
  IconButton: ({ kind, pressed, ...rest }) => <IconButton tone={kind ?? 'quiet'} aria-pressed={pressed} {...rest} />,
  Window: ({ wide, ...rest }) => <Dialog size={wide ? 'large' : 'medium'} {...rest} />,
  Empty,
  Files: FileList,
  Kind,
  Diff: DiffView,
  Field,
  Choice: ({ label, hint, children }) => (
    <div className="choice-row">
      <span>
        {label}
        {hint && <span className="field__hint">{hint}</span>}
      </span>
      {children}
    </div>
  ),
  Card: ({ title, mark, children }) => (
    <section className="panel">
      {title && <CardTitle title={title} mark={mark} />}
      {children}
    </section>
  ),
  Tag: ({ tone = 'plain', icon, title, children }) => {
    const Icon = iconFor(tone, icon);
    return (
      <Badge tone={TONES[tone]} title={title}>
        {Icon && <Icon size={12} aria-hidden />}
        {children}
      </Badge>
    );
  },
  Claim,
  Note: ({ children }) => (
    <div className="callout callout--warning note-row">
      <Info size={16} aria-hidden />
      <div>{children}</div>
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
  Views: ({ label, value, options, onChange }) => (
    <div className="seg" role="group" aria-label={label} onClickCapture={useBrings(value)}>
      {options.map((option) => (
        <button key={option.id} type="button" aria-pressed={option.id === value} aria-description={option.description}
          data-tour={option.tour} onClick={() => onChange(option.id)}>
          {option.label}
        </button>
      ))}
    </div>
  ),
  Panes: ({ head, left, right, rightKey, rightLabel, pageLabel }) => (
    <div className={`split split--hub ${head ? 'split--headed' : ''}${right === undefined ? ' split--single' : ''}`}>
      {head && <div className="split__head">{head}</div>}
      {right === undefined ? (
        <section className={pageLabel ? 'split__body whole' : 'split__body'} aria-label={pageLabel}>{left}</section>
      ) : (
        <>
          <div className="split__list">{left}</div>
          <section className="split__detail hub-detail" aria-label={rightLabel} key={rightKey}>
            {right}
          </section>
        </>
      )}
    </div>
  ),
  Page: ({ label, children }) => (
    <section className="whole" aria-label={label}>
      {children}
    </section>
  ),
  // On phones the right side is below the list and comes into view.
  useShowRight: () => () =>
    requestAnimationFrame(() => {
      if (matchMedia('(max-width: 760px)').matches) document.querySelector('.hub-detail')?.scrollIntoView();
    }),
  Rows: ({ label, children }) => (
    <Gliding className="commits hub-rows" aria-label={label}>
      {children}
    </Gliding>
  ),
  Row: ({ current, onOpen, title, marks, note }) => (
    <li className={current ? 'commits__current' : ''}>
      <button type="button" aria-current={current || undefined} onClick={onOpen}>
        <span className="commits__text">
          <span className="commits__subject">
            <span className="hub-rows__name">{title}</span>
            {marks}
          </span>
          {note && <span className="commits__meta">{note}</span>}
        </span>
      </button>
    </li>
  ),
  names: {
    input: 'input',
    check: 'check',
    muted: 'muted',
    none: 'hint',
    mono: 'mono',
    raw: 'raw',
    row: 'inline',
    stack: 'stack',
    menu: 'menu',
    iconLink: 'button button--quiet button--icon',
  },
};
