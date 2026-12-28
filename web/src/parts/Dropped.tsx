import { ChevronDown, type LucideIcon } from 'lucide-react';
import { useEffect, useId, useRef, useState, type KeyboardEvent, type ReactNode } from 'react';
import { listIsOpen } from '../lib/windows';
import { Lifted } from './Lifted';
import './dropped.css';

interface Props {
  icon: LucideIcon;
  /** What can be decided here. It is read aloud before what was chosen. */
  label: string;
  /** What was chosen. */
  value: ReactNode;
  /** The same in words, where `value` leaves something out. */
  spoken?: string;
  /** Needs a second look: something is missing, or it may do everything. */
  hot?: boolean;
  side?: 'start' | 'end';
  className?: string;
  disabled?: boolean;
  onOpen?: () => void;
  children: (close: () => void) => ReactNode;
}

/** A quiet button that says what was chosen, and a panel to change it. */
export function Dropped({ icon: Picture, label, value, spoken, hot, side = 'start', className = '', disabled, onOpen, children }: Props) {
  const [open, setOpen] = useState(false);
  const box = useRef<HTMLSpanElement>(null);
  const button = useRef<HTMLButtonElement>(null);
  const id = useId();
  useEffect(() => {
    if (!open) return;
    const panel = box.current!.querySelector<HTMLElement>('[role=dialog]')!;
    (panel.querySelector<HTMLElement>('[data-focus], [aria-pressed=true]') ?? panel).focus({ preventScroll: true });
    const leave = (event: Event) => {
      if (!box.current?.contains(event.target as Node)) setOpen(false);
    };
    // What had the focus can be gone, such as a button that is not needed any more. Escape still closes.
    const escape = (event: globalThis.KeyboardEvent) => {
      if (event.key !== 'Escape' || event.defaultPrevented || document.activeElement !== document.body || listIsOpen()) return;
      event.preventDefault();
      close();
    };
    addEventListener('pointerdown', leave);
    addEventListener('focusin', leave);
    addEventListener('keydown', escape);
    return () => {
      removeEventListener('keydown', escape);
      removeEventListener('pointerdown', leave);
      removeEventListener('focusin', leave);
    };
  }, [open]);
  const close = () => {
    setOpen(false);
    button.current?.focus({ preventScroll: true });
  };
  const onKeys = (event: KeyboardEvent) => {
    if (!open) return;
    // Enter in a field of the panel would send the form around it.
    const enters = event.key === 'Enter' && event.target instanceof HTMLInputElement && !event.nativeEvent.isComposing;
    if (!enters && (event.key !== 'Escape' || listIsOpen())) return;
    event.preventDefault();
    event.stopPropagation();
    close();
  };
  return (
    <span ref={box} className="dropped" onKeyDown={onKeys}>
      <button
        ref={button}
        type="button"
        disabled={disabled}
        className="chip"
        data-hot={hot || undefined}
        aria-haspopup="dialog"
        aria-expanded={open}
        aria-controls={open ? id : undefined}
        aria-label={spoken && `${label}: ${spoken}`}
        title={label}
        onClick={() => {
          if (open) return close();
          onOpen?.();
          setOpen(true);
        }}
      >
        <Picture size={16} aria-hidden />
        <span className="chip__value">{value}</span>
        <ChevronDown className="chip__more" size={14} aria-hidden />
      </button>
      {open && (
        <Lifted at={button} side={side} id={id} role="dialog" aria-label={label} tabIndex={-1} className={`drop-panel ${className}`}>
          {children(close)}
        </Lifted>
      )}
    </span>
  );
}

interface OptionProps {
  icon?: LucideIcon;
  title: string;
  note?: ReactNode;
  end?: ReactNode;
  chosen: boolean;
  disabled?: boolean;
  onChoose: () => void;
}

/** One of several choices, with what it means. */
export function Option({ icon: Picture, title, note, end, chosen, disabled, onChoose }: OptionProps) {
  const about = useId();
  return (
    <button type="button" className="option-row" disabled={disabled} aria-pressed={chosen} aria-label={title} aria-describedby={note ? about : undefined} onClick={onChoose}>
      {Picture && <Picture size={17} aria-hidden />}
      <span className="option-row__words">
        <strong>{title}</strong>
        {note && <small id={about}>{note}</small>}
      </span>
      {end && <small className="option-row__end">{end}</small>}
    </button>
  );
}
