import { Info } from 'lucide-react';
import type { Kit } from '../parts/kit';
import { Badge, Button, Field, Loading, Problem } from './components/ui';

const TONES = { good: 'success', active: 'primary', plain: 'plain', warning: 'warning', problem: 'danger' } as const;

/** The shared parts in OwO style. */
export const kit: Kit = {
  Button: ({ kind, label, ...rest }) => <Button tone={kind ?? 'plain'} aria-label={label} {...rest} />,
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
  Card: ({ title, children }) => (
    <section className="panel">
      {title && <h2>{title}</h2>}
      {children}
    </section>
  ),
  Tag: ({ tone = 'plain', icon: Icon, title, children }) => (
    <Badge tone={TONES[tone]} title={title}>
      {Icon && <Icon size={12} aria-hidden />}
      {children}
    </Badge>
  ),
  Note: ({ children }) => (
    <div className="callout callout--warning note-row">
      <Info size={16} aria-hidden />
      <div>{children}</div>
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
  Views: ({ label, value, options, onChange }) => (
    <div className="inline" role="group" aria-label={label}>
      {options.map((option) => (
        <Button key={option.id} aria-pressed={option.id === value} onClick={() => onChange(option.id)}>
          {option.label}
        </Button>
      ))}
    </div>
  ),
  names: {
    input: 'input',
    check: 'check',
    muted: 'muted',
    mono: 'mono',
    raw: 'raw',
    row: 'inline',
    stack: 'stack',
  },
};
