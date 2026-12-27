import { ChevronDown } from 'lucide-react';
import { useEffect, useId, useRef, useState, type KeyboardEvent } from 'react';
import type { ShellChoice } from '../../api/types';
import { useI18n } from '../../i18n';
import { useKit } from '../../parts/kit';
import { Lifted } from '../../parts/Lifted';

interface Props {
  shells: ShellChoice[];
  busy: boolean;
  onChoose: (id: number) => void;
}

export function ShellMenu({ shells, busy, onChoose }: Props) {
  const { t } = useI18n();
  const { IconButton } = useKit();
  const box = useRef<HTMLDivElement>(null);
  const items = () => [...(box.current?.querySelectorAll<HTMLButtonElement>('[role=menuitem]') ?? [])];
  const id = useId();
  const [open, setOpen] = useState(false);
  const label = t('terminal.open_with');
  useEffect(() => {
    if (!open) return;
    box.current?.querySelector<HTMLElement>('[role=menuitem]')?.focus();
    const outside = (event: Event) => {
      if (!box.current?.contains(event.target as Node)) setOpen(false);
    };
    addEventListener('pointerdown', outside);
    addEventListener('focusin', outside);
    return () => {
      removeEventListener('pointerdown', outside);
      removeEventListener('focusin', outside);
    };
  }, [open]);
  const shut = () => {
    setOpen(false);
    box.current?.querySelector('button')?.focus();
  };
  const keys = (event: KeyboardEvent) => {
    if (!open) return;
    if (event.key === 'Escape') {
      event.preventDefault();
      event.stopPropagation();
      return shut();
    }
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (!step) return;
    event.preventDefault();
    const buttons = items();
    const at = buttons.indexOf(document.activeElement as HTMLButtonElement);
    buttons[(at + step + buttons.length) % buttons.length]?.focus();
  };
  return (
    <div ref={box} onKeyDown={keys}>
      <IconButton
        icon={ChevronDown}
        label={label}
        busy={busy}
        aria-haspopup="menu"
        aria-expanded={open}
        aria-controls={open ? id : undefined}
        onClick={() => setOpen(!open)}
      />
      {open && (
        <Lifted at={box} above id={id} role="menu" aria-label={label} className="terminal__shell-menu">
          {shells.map((shell) => (
            <button key={shell.id} type="button" role="menuitem" tabIndex={-1} onClick={() => {
              shut();
              if (!busy) onChoose(shell.id);
            }}>
              {shell.name}
            </button>
          ))}
        </Lifted>
      )}
    </div>
  );
}
