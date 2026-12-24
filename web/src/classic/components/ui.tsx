import { EqualApproximately, Loader2, PlugZap, X, type LucideIcon } from 'lucide-react';
import { useEffect, useId, useRef, type ButtonHTMLAttributes, type ReactNode } from 'react';
import type { ApiError } from '../../api/client';
import { useI18n } from '../../i18n';
import { showWindow } from '../../lib/windows';

interface ButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  icon?: LucideIcon;
  /** `remove` is quiet with red words. It asks first, and there the button is `danger`. */
  tone?: 'primary' | 'plain' | 'quiet' | 'remove' | 'danger';
  busy?: boolean;
}

export function Button({ icon: Icon, tone = 'plain', busy, children, disabled, className = '', ...rest }: ButtonProps) {
  return (
    <button
      type="button"
      className={`button button--${tone === 'remove' ? 'quiet button--remove' : tone} ${children ? '' : 'button--icon'} ${className}`}
      disabled={disabled || busy}
      aria-busy={busy || undefined}
      {...rest}
    >
      {busy ? <Loader2 className="spin" size={16} aria-hidden /> : Icon && <Icon size={16} aria-hidden />}
      {children && <span>{children}</span>}
    </button>
  );
}

/** A button with only a picture. The label is read aloud and shown on hover. */
export function IconButton({ label, ...rest }: ButtonProps & { label: string; icon: LucideIcon }) {
  return <Button tone="quiet" aria-label={label} title={label} {...rest} />;
}

interface DialogProps {
  title: string;
  onClose: () => void;
  size?: 'small' | 'medium' | 'wide' | 'large';
  footer?: ReactNode;
  children: ReactNode;
}

/** The browser keeps the focus inside, closes on Escape and gives it back. */
export function Dialog({ title, onClose, size = 'medium', footer, children }: DialogProps) {
  const { t } = useI18n();
  const element = useRef<HTMLDialogElement>(null);
  const heading = useId();
  useEffect(() => {
    const dialog = element.current!;
    const before = document.activeElement;
    const close = showWindow(dialog);
    // React's `autoFocus` runs before the dialog is open and has no effect.
    dialog.querySelector<HTMLElement>('[data-focus]')?.focus();
    return () => {
      close();
      if (before instanceof HTMLElement) before.focus();
    };
  }, []);
  return (
    <dialog
      ref={element}
      className={`dialog dialog--${size}`}
      aria-labelledby={heading}
      onCancel={(event) => {
        event.preventDefault();
        // Another dialog in this one closes only itself.
        if (event.target !== event.currentTarget) return;
        onClose();
      }}
    >
      <header className="dialog__header">
        <h2 id={heading}>{title}</h2>
        <IconButton icon={X} label={t('common.close')} onClick={onClose} />
      </header>
      <div className="dialog__body">{children}</div>
      {footer && <footer className="dialog__footer">{footer}</footer>}
    </dialog>
  );
}

export function Field({ label, hint, children }: { label: string; hint?: ReactNode; children: ReactNode }) {
  return (
    <label className="field">
      <span className="field__label">{label}</span>
      {children}
      {hint && <span className="field__hint">{hint}</span>}
    </label>
  );
}

export function Loading({ label }: { label?: string }) {
  const { t } = useI18n();
  return (
    <p className="state" role="status">
      <Loader2 className="spin" size={18} aria-hidden /> {label ?? t('common.loading')}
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

export function Empty({ icon: Icon, title, heading, children }: EmptyProps) {
  const Title = heading ? 'h1' : 'p';
  return (
    <div className="state state--empty">
      <Icon size={28} aria-hidden />
      <Title className="state__title">{title}</Title>
      {children}
    </div>
  );
}

export function Problem({ error, onRetry }: { error: ApiError; onRetry?: () => void }) {
  const { t, explain } = useI18n();
  return (
    <div className="state state--problem" role="alert">
      <p className="state__title">{explain(error)}</p>
      {error.detail && <pre className="raw">{error.detail}</pre>}
      {onRetry && <Button onClick={onRetry}>{t('common.retry')}</Button>}
    </div>
  );
}

export function Badge({ tone = 'plain', title, children }: { tone?: string; title?: string; children: ReactNode }) {
  return (
    <span className={`badge badge--${tone}`} title={title}>
      {children}
    </span>
  );
}

/** What a model concluded. It has to be found at once, because it is to be checked. */
export function Claim({ label, busy, children }: { label?: string; busy?: boolean; children: ReactNode }) {
  const { t } = useI18n();
  return (
    <section className="claim" aria-label={label} aria-busy={busy || undefined}>
      <EqualApproximately aria-hidden />
      <strong>{t('mark.inf')}</strong>
      {children}
    </section>
  );
}

/** Fills the window when nothing else can be shown. */
export function FullProblem(props: { error: ApiError; onRetry?: () => void }) {
  return (
    <main className="center">
      <Problem {...props} />
    </main>
  );
}

export function SignedOut() {
  const { t } = useI18n();
  return (
    <main className="center">
      <Empty heading icon={PlugZap} title={t('signin.title')}>
        <p>{t('signin.text')}</p>
        <pre className="raw">owo-git-agent link</pre>
      </Empty>
    </main>
  );
}
