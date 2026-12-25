import {
  ArrowDownToLine,
  ArrowUpFromLine,
  ChevronDown,
  PanelLeft,
  RefreshCw,
  type LucideIcon,
} from 'lucide-react';
import { useEffect, useId, useRef, useState, type KeyboardEvent, type ReactNode, type Ref } from 'react';
import { useI18n } from '../i18n';
import type { ProjectState } from '../logic/project';
import { Lifted } from '../parts/Lifted';
import { useVisitNotice } from '../logic/visits';
import { useTabRow } from '../parts/useTabRow';
import { Bar } from './Bar';
import { Btn, Icon, IconBtn, Seg, type SegProps } from './kit';
import { useRoom } from './room';

interface Props {
  inert: boolean;
  /** Navigation and title. */
  start: ReactNode;
  /** Switch between views. */
  center?: ReactNode;
  /** Main actions. */
  end?: ReactNode;
  /** Something urgent, on a line of its own. Not a `div`. */
  below?: ReactNode;
}

/** At most three groups that float over the content. */
export function Toolbar({ inert, start, center, end, below }: Props) {
  return (
    <Bar as="header" height="--top" className="top" data-bars inert={inert}>
      <div>{start}</div>
      {center}
      <div>{end}</div>
      {below}
    </Bar>
  );
}

/** The tabs, in the middle. Where they do not fit, they are dragged sideways. */
export function Views<T extends string>({ value, options, onChange }: Pick<SegProps<T>, 'value' | 'options' | 'onChange'>) {
  const { t } = useI18n();
  const row = useTabRow(value);
  const views = useRef<HTMLDivElement>(null);
  useRoom(views);
  return (
    <div ref={views} className="views glass">
      <div ref={row} className="tab-row">
        <Seg tabs="main" label={t('common.views')} value={value} options={options} onChange={onChange} />
      </div>
    </div>
  );
}

export function SideToggle({ open, onToggle, ref }: { open: boolean; onToggle: () => void; ref: Ref<HTMLButtonElement> }) {
  const { t } = useI18n();
  // The notice is at the foot of the list, where nobody sees it now.
  const visit = useVisitNotice();
  const hidden = open ? undefined : visit?.words;
  const label = [t(open ? 'sidebar.close' : 'sidebar.open'), hidden].filter(Boolean).join(' · ');
  return (
    <button
      ref={ref}
      type="button"
      className="icon-btn glass side-toggle"
      aria-expanded={open}
      aria-label={label}
      title={label}
      data-news={hidden}
      onClick={onToggle}
    >
      <Icon of={PanelLeft} />
    </button>
  );
}

interface Action {
  id: 'fetch' | 'pull' | 'push';
  icon: LucideIcon;
  label: string;
  possible: boolean;
  run: () => void;
}

/**
 * One button that always offers what makes sense next. The other two are in
 * its menu, so nothing is lost and nobody has to choose among three.
 */
export function SyncButton({ state }: { state: ProjectState }) {
  const { t } = useI18n();
  const { data, busy } = state;
  const [open, setOpen] = useState(false);
  const box = useRef<HTMLDivElement>(null);
  const menu = useId();
  const count = (text: string, number: number | undefined) => (number ? `${text} ${number}` : text);
  const actions: Record<Action['id'], Action> = {
    fetch: { id: 'fetch', icon: RefreshCw, label: t('sync.fetch'), possible: true, run: state.fetch },
    pull: {
      id: 'pull',
      icon: ArrowDownToLine,
      label: count(t('sync.pull'), data?.behind),
      possible: state.canPull,
      run: state.pull,
    },
    push: {
      id: 'push',
      icon: ArrowUpFromLine,
      label: count(t('sync.push'), data?.ahead),
      possible: state.canPush,
      run: state.push,
    },
  };
  const next = data?.behind ? actions.pull : data?.ahead ? actions.push : actions.fetch;
  const working = Object.values(actions).find((action) => action.id === busy) ?? next;

  useEffect(() => {
    if (!open) return;
    box.current?.querySelector<HTMLElement>('[role=menuitem]:not(:disabled)')?.focus();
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
    const items = [...box.current!.querySelectorAll<HTMLElement>('[role=menuitem]:not(:disabled)')];
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (step) {
      event.preventDefault();
      const at = items.indexOf(document.activeElement as HTMLElement);
      items[(at + step + items.length) % items.length]?.focus();
    }
    if (event.key === 'Escape') {
      event.stopPropagation();
      setOpen(false);
      box.current?.querySelector<HTMLElement>('[aria-haspopup]')?.focus();
    }
  };
  return (
    <div className="anchor" ref={box} data-tour="sync" onKeyDown={onKeys}>
      <div className="joined glass">
        <Btn
          icon={working.icon}
          // Nothing new to pull or push: on phones the icon says enough.
          className={working.id === 'fetch' ? 'calm' : ''}
          busy={working.id === busy}
          title={state.fetchState ?? working.label}
          onClick={working.run}
        >
          {working.label}
        </Btn>
        <IconBtn
          icon={ChevronDown}
          label={t('sync.more')}
          aria-haspopup="menu"
          aria-expanded={open}
          aria-controls={menu}
          onClick={() => setOpen(!open)}
        />
      </div>
      {open && (
        <Lifted at={box} id={menu} role="menu" aria-label={t('sync.more')}>
          {Object.values(actions).map((action) => (
            <button
              key={action.id}
              type="button"
              role="menuitem"
              disabled={!action.possible || busy !== null}
              onClick={() => {
                setOpen(false);
                action.run();
              }}
            >
              <Icon of={action.icon} />
              {action.label}
            </button>
          ))}
        </Lifted>
      )}
    </div>
  );
}
