import { X } from 'lucide-react';
import { useId, type ReactNode } from 'react';
import { useI18n } from '../i18n';
import { useModal } from '../parts/useModal';
import { IconBtn } from './kit';

interface Props {
  title: string;
  wide?: boolean;
  /** Room for two short columns. */
  middle?: boolean;
  /** A click beside it does not close it: it warns, came up by itself, or is at work. */
  stays?: boolean;
  /** The `id` of what is read aloud together with the title. */
  describedBy?: string;
  /** A label at the end of the line of the title. */
  mark?: ReactNode;
  onClose: () => void;
  footer?: ReactNode;
  children: ReactNode;
}

/** In the middle of the screen. The head and the buttons stay, the rest scrolls. */
export function Window({ title, wide, middle, stays, describedBy, mark, onClose, footer, children }: Props) {
  const { t } = useI18n();
  const modal = useModal({ onClose, stays, saves: Boolean(footer) });
  const heading = useId();
  return (
    <dialog
      {...modal}
      className={`alert window glass thick raised ${wide ? 'wide-window' : middle ? 'middle-window' : ''}`}
      aria-labelledby={heading}
      aria-describedby={describedBy}
    >
      <header className="window-h">
        <h2 id={heading} tabIndex={-1}>
          {title}
        </h2>
        {mark}
        <IconBtn icon={X} data-close label={t('common.close')} onClick={onClose} />
      </header>
      <div className="window-b scroll stack">{children}</div>
      {footer && <footer className="window-f">{footer}</footer>}
    </dialog>
  );
}
