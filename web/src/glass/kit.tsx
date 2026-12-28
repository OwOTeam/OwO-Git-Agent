import {
  CloudOff,
  Equal,
  EqualApproximately,
  Loader2,
  PlugZap,
  RefreshCw,
  TriangleAlert,
  type LucideIcon,
} from 'lucide-react';
import { Fragment, useLayoutEffect, useRef, type ButtonHTMLAttributes, type ReactNode } from 'react';
import type { ApiError } from '../api/client';
import { useI18n } from '../i18n';
import type { Reached } from '../lib/transfers';
import { onTabKeys } from '../lib/tabKeys';
import { Ring } from '../parts/Ring';
import { Details } from '../parts/Unfold';
import { useBrings, useReplaced } from '../parts/useBrings';
import { useTabBreaks } from '../parts/useTabBreaks';
import { usePress } from '../parts/usePress';
import { slide } from './motion';

export function Icon({ of: Picture, className = '' }: { of: LucideIcon; className?: string }) {
  return <Picture className={`i ${className}`} aria-hidden />;
}

interface BtnProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  /** `primary` at most once per screen, `danger` only to confirm. `remove` asks first, `caution` is orange. */
  kind?: 'primary' | 'quiet' | 'remove' | 'caution' | 'danger';
  small?: boolean;
  glass?: boolean;
  icon?: LucideIcon;
  /** In place of the picture: how far it is. */
  ring?: Reached;
  busy?: boolean;
  disabledReason?: string;
}

export function Btn({ kind, small, glass, icon, ring, busy, className = '', children, ...rest }: BtnProps) {
  const press = usePress({ busy, ...rest });
  const classes = ['btn', kind, kind === 'remove' && 'quiet', small && 'small', glass && 'glass', className].filter(Boolean).join(' ');
  return (
    <button type="button" className={classes} {...press}>
      {busy ? <Icon of={Loader2} className="spin" /> : ring ? <Ring {...ring} /> : icon && <Icon of={icon} />}
      <span>{children}</span>
    </button>
  );
}

interface IconBtnProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  icon: LucideIcon;
  label: string;
  glass?: boolean;
  busy?: boolean;
  disabledReason?: string;
}

export function IconBtn({ icon, label, glass, className = '', ...rest }: IconBtnProps) {
  const press = usePress(rest);
  return (
    <button
      type="button"
      className={`icon-btn ${glass ? 'glass' : ''} ${className}`}
      aria-label={label}
      title={label}
      {...press}
    >
      <Icon of={icon} />
    </button>
  );
}

export interface SegProps<T extends string> {
  label: string;
  value: T;
  options: { id: T; label: ReactNode; count?: number }[];
  onChange: (id: T) => void;
  /** Switches between views, so it is announced as tabs. */
  tabs?: string;
  glass?: boolean;
  className?: string;
}

/** Two to five choices side by side. The raised part slides to the new choice. */
export function Seg<T extends string>({ label, value, options, onChange, tabs, glass, className = '' }: SegProps<T>) {
  const box = useRef<HTMLDivElement>(null);
  const breaks = useTabBreaks(box, className === 'tab-row' ? '.top' : null, options.map(({ id }) => id).join());
  const place = useRef<{ value: T; left: number; width: number } | null>(null);
  const brings = useBrings(value);
  useLayoutEffect(() => {
    const now = box.current?.querySelector<HTMLElement>('[aria-pressed=true],[aria-selected=true]');
    if (!now) return;
    const before = place.current;
    if (before && before.value !== value && before.width) slide(before, now);
    place.current = { value, left: now.offsetLeft, width: now.offsetWidth };
  });
  return (
    <div
      ref={box}
      className={`seg ${glass ? 'glass' : ''} ${className}`}
      role={tabs ? 'tablist' : 'group'}
      aria-label={label}
      onKeyDown={tabs ? onTabKeys : undefined}
      onClickCapture={brings}
    >
      {options.map((option, index) => {
        const chosen = option.id === value;
        const state = tabs
          ? { role: 'tab', 'aria-selected': chosen, 'aria-controls': tabs, tabIndex: chosen ? 0 : -1, 'data-tour': `view-${option.id}` }
          : { 'aria-pressed': chosen };
        return (
          <Fragment key={option.id}>
            {breaks.includes(index) && <br aria-hidden />}
            <button type="button" onClick={() => onChange(option.id)} data-count={option.count || undefined} {...state}>
              {option.label}
              {option.count ? ` ${option.count}` : ''}
            </button>
          </Fragment>
        );
      })}
    </div>
  );
}

export function Field({ label, hint, children }: { label: string; hint?: ReactNode; children: ReactNode }) {
  return (
    <label className="field">
      <span className="small">
        <strong>{label}</strong>
      </span>
      {children}
      {hint && <span className="small muted">{hint}</span>}
    </label>
  );
}

export function Loading({ label }: { label?: string }) {
  const { t } = useI18n();
  return (
    <p ref={useReplaced<HTMLParagraphElement>()} className="row muted" role="status" data-find-loading>
      <Icon of={Loader2} className="spin" /> {label ?? t('common.loading')}
    </p>
  );
}

interface EmptyProps {
  icon: LucideIcon;
  title: string;
  /** The title is the main heading of the page. */
  heading?: boolean;
  children?: ReactNode;
}

/** Says why there is nothing and what to do next. */
export function Empty({ icon, title, heading, children }: EmptyProps) {
  const Title = heading ? 'h1' : 'h2';
  return (
    <div className="state">
      <span className="glyph">
        <Icon of={icon} />
      </span>
      <Title>{title}</Title>
      {children}
    </div>
  );
}

export function Problem({ error, onRetry }: { error: ApiError; onRetry?: () => void }) {
  const { t, explain } = useI18n();
  return (
    <div className="note failed" role="alert">
      <Icon of={TriangleAlert} />
      <div>
        <strong>{explain(error)}</strong>
        <RawText text={error.detail} />
        {onRetry && (
          <span>
            <Btn icon={RefreshCw} onClick={onRetry}>{t('common.try_again')}</Btn>
          </span>
        )}
      </div>
    </div>
  );
}

/** Original text of Git or a provider, folded up. */
export function RawText({ text, ...rest }: { text: string | undefined; open?: boolean; onToggle?: (open: boolean) => void }) {
  const { t } = useI18n();
  if (!text) return null;
  return (
    <Disclose summary={t('common.details')} {...rest}>
      <pre className="raw">{text}</pre>
    </Disclose>
  );
}

interface DiscloseProps {
  summary: string;
  open?: boolean;
  onToggle?: (open: boolean) => void;
  children: ReactNode;
}

export function Disclose({ summary, open, onToggle, children }: DiscloseProps) {
  return (
    <Details className="disclose" open={open} onToggle={onToggle}>
      <summary>{summary}</summary>
      {children}
    </Details>
  );
}

/**
 * Says where a statement comes from: worked out by the program, or written by
 * a model and to be checked. Only the latter has a colour, because that is what
 * people look for. "=" and "≈" next to each other explain themselves.
 */
export function Statement({ from, children }: { from: 'calc' | 'inf'; children: ReactNode }) {
  const { t } = useI18n();
  return (
    <div className="claim" data-kind={from}>
      <span className="km">
        <Icon of={from === 'calc' ? Equal : EqualApproximately} />
      </span>
      <strong>{t(`mark.${from}`)}</strong>
      {children}
    </div>
  );
}

export function FullProblem({ error, onRetry }: { error: ApiError; onRetry?: () => void }) {
  const { t, explain } = useI18n();
  return (
    <main className="full">
      <div className="card">
        <Empty heading icon={CloudOff} title={explain(error)}>
          {error.detail && <pre className="raw">{error.detail}</pre>}
          {onRetry && (
            <Btn icon={RefreshCw} onClick={onRetry}>
              {t('common.try_again')}
            </Btn>
          )}
        </Empty>
      </div>
    </main>
  );
}

export function SignedOut() {
  const { t } = useI18n();
  return (
    <main className="full">
      <div className="card">
        <Empty heading icon={PlugZap} title={t('signin.title')}>
          <p>{t('signin.text')}</p>
          <pre className="raw">owo-git-agent link</pre>
        </Empty>
      </div>
    </main>
  );
}
