import { EqualApproximately, Loader2, PlugZap, RefreshCw, type LucideIcon } from 'lucide-react';
import { useId, type ButtonHTMLAttributes, type ReactNode } from 'react';
import type { ApiError } from '../../api/client';
import { useI18n } from '../../i18n';
import type { Reached } from '../../lib/transfers';
import { CloseButton } from '../../parts/CloseButton';
import { Ring } from '../../parts/Ring';
import { useReplaced } from '../../parts/useBrings';
import { useModal } from '../../parts/useModal';
import { usePress } from '../../parts/usePress';

interface ButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  icon?: LucideIcon;
  /** In place of the picture: how far it is. */
  ring?: Reached;
  /** `remove` is quiet with red words. It asks first, and there the button is `danger`. */
  tone?: 'primary' | 'plain' | 'quiet' | 'remove' | 'caution' | 'danger';
  busy?: boolean;
  disabledReason?: string;
  /** Lies at its edge, and takes no room. */
  mark?: ReactNode;
}

export function Button({ icon: Icon, ring, tone = 'plain', busy, mark, children, className = '', ...rest }: ButtonProps) {
  const press = usePress({ busy, ...rest });
  return (
    <button
      type="button"
      className={`button button--${tone === 'remove' ? 'quiet button--remove' : tone} ${children ? '' : 'button--icon'} ${className}`}
      {...press}
    >
      {busy ? (
        <Loader2 className="spin" size={16} aria-hidden />
      ) : ring ? (
        <Ring {...ring} />
      ) : (
        Icon && <Icon size={16} aria-hidden />
      )}
      {children && <span>{children}</span>}
      {mark}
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
  /** A click beside it does not close it: it warns, came up by itself, or is at work. */
  stays?: boolean;
  /** The `id` of what is read aloud together with the title. */
  describedBy?: string;
  /** A label at the end of the line of the title. */
  mark?: ReactNode;
  footer?: ReactNode;
  children: ReactNode;
}

export function Dialog({ title, onClose, size = 'medium', stays, describedBy, mark, footer, children }: DialogProps) {
  const heading = useId();
  const modal = useModal({ onClose, stays, saves: Boolean(footer) });
  return (
    <dialog {...modal} className={`dialog dialog--${size}`} aria-labelledby={heading} aria-describedby={describedBy}>
      <header className="dialog__header">
        <h2 id={heading}>{title}</h2>
        {mark}
        <CloseButton onClick={onClose} />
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
    <p ref={useReplaced<HTMLParagraphElement>()} className="state" role="status" data-find-loading>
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
      {onRetry && <Button icon={RefreshCw} onClick={onRetry}>{t('common.try_again')}</Button>}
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
