import { X } from 'lucide-react';
import { useEffect, useId, useRef, type ReactNode } from 'react';
import { useI18n } from '../i18n';
import { showWindow } from '../lib/windows';
import { IconBtn } from './kit';

interface Props {
  title: string;
  wide?: boolean;
  /** Room for two short columns. */
  middle?: boolean;
  onClose: () => void;
  footer?: ReactNode;
  children: ReactNode;
}

/** In the middle of the screen. The head and the buttons stay, the rest scrolls. */
export function Window({ title, wide, middle, onClose, footer, children }: Props) {
  const { t } = useI18n();
  const element = useRef<HTMLDialogElement>(null);
  const heading = useId();
  useEffect(() => {
    const dialog = element.current!;
    const before = document.activeElement;
    const close = showWindow(dialog);
    (dialog.querySelector<HTMLElement>('[data-focus]') ?? dialog.querySelector<HTMLElement>('h2'))?.focus();
    return () => {
      close();
      if (before instanceof HTMLElement) before.focus();
    };
  }, []);
  return (
    <dialog
      ref={element}
      className={`alert window glass thick raised ${wide ? 'wide-window' : middle ? 'middle-window' : ''}`}
      aria-labelledby={heading}
      onCancel={(event) => {
        event.preventDefault();
        onClose();
      }}
    >
      <header className="window-h">
        <h2 id={heading} tabIndex={-1}>
          {title}
        </h2>
        <IconBtn icon={X} label={t('common.close')} onClick={onClose} />
      </header>
      <div className="window-b scroll stack">{children}</div>
      {footer && <footer className="window-f">{footer}</footer>}
    </dialog>
  );
}
