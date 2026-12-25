import type { LucideIcon } from 'lucide-react';
import { useEffect, useId, useRef, useState, type KeyboardEvent } from 'react';
import { useI18n } from '../i18n';
import type { Tab } from '../logic/project';
import { Lifted } from '../parts/Lifted';

interface Props {
  tabs: Tab[];
  /** Set if one of these views is open. The button then carries its name. */
  current: Tab | null;
  icons: Record<Tab, LucideIcon>;
  other: LucideIcon;
  onChoose: (tab: Tab) => void;
}

/** On phones: the views that do not fit along the bottom. */
export function MoreViews({ tabs, current, icons, other, onChoose }: Props) {
  const { t } = useI18n();
  const [open, setOpen] = useState(false);
  const box = useRef<HTMLDivElement>(null);
  const button = useRef<HTMLButtonElement>(null);
  const menu = useId();
  const Main = current ? icons[current] : other;
  useEffect(() => {
    if (!open) return;
    box.current?.querySelector<HTMLElement>('[role=menuitemradio]')?.focus();
    const close = (event: Event) => {
      if (!box.current?.contains(event.target as Node)) setOpen(false);
    };
    addEventListener('pointerdown', close);
    addEventListener('focusin', close);
    return () => {
      removeEventListener('pointerdown', close);
      removeEventListener('focusin', close);
    };
  }, [open]);
  const onKeys = (event: KeyboardEvent) => {
    if (!open) return;
    const items = [...box.current!.querySelectorAll<HTMLElement>('[role=menuitemradio]')];
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (step) {
      event.preventDefault();
      items[(items.indexOf(document.activeElement as HTMLElement) + step + items.length) % items.length]?.focus();
    }
    if (event.key === 'Escape') {
      event.stopPropagation();
      setOpen(false);
      button.current?.focus();
    }
  };
  return (
    <div className="more-views" ref={box} onKeyDown={onKeys}>
      <button
        ref={button}
        type="button"
        data-current={current ?? undefined}
        data-tour={tabs.map((tab) => `view-${tab}`).join(' ')}
        aria-haspopup="menu"
        aria-expanded={open}
        aria-controls={menu}
        onClick={() => setOpen(!open)}
      >
        <Main size={20} className="i" aria-hidden />
        <span>{current ? t(`tab.${current}`) : t('common.more')}</span>
      </button>
      {open && (
        <Lifted at={box} above className="more-views__menu" id={menu} role="menu" aria-label={t('common.more')}>
          {tabs.map((tab) => {
            const Icon = icons[tab];
            return (
              <button
                key={tab}
                type="button"
                role="menuitemradio"
                aria-checked={tab === current}
                onClick={() => {
                  setOpen(false);
                  onChoose(tab);
                }}
              >
                <Icon size={18} className="i" aria-hidden />
                {t(`tab.${tab}`)}
              </button>
            );
          })}
        </Lifted>
      )}
    </div>
  );
}
