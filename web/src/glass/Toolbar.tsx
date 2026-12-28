import {
  ArrowDownToLine,
  ArrowUpFromLine,
  ChevronDown,
  PanelLeft,
  RefreshCw,
} from 'lucide-react';
import { useEffect, useId, useLayoutEffect, useRef, useState, type KeyboardEvent, type ReactNode, type Ref } from 'react';
import { useI18n } from '../i18n';
import { CornerLamp } from '../features/lamps/Lamp';
import { useLampSign } from '../logic/lamps';
import type { ProjectState } from '../logic/project';
import { lens } from '../lib/lens';
import { Lifted } from '../parts/Lifted';
import { useVisitNotice } from '../logic/visits';
import { usePress } from '../parts/usePress';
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
  useLayoutEffect(() => lens(views.current), []);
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
  // The notice is at the foot of the list, where nobody sees it now. Neither are the lamps.
  const visit = useVisitNotice();
  const sign = useLampSign();
  const hidden = open ? undefined : visit?.words;
  const lamps = open ? null : sign;
  const words = [t(open ? 'sidebar.close' : 'sidebar.open'), hidden, ...(lamps?.lines ?? [])].filter(Boolean);
  return (
    <button
      ref={ref}
      type="button"
      className="icon-btn glass side-toggle"
      aria-expanded={open}
      aria-label={words.join(' · ')}
      title={words.join('\n')}
      data-news={hidden}
      onClick={onToggle}
    >
      <Icon of={PanelLeft} />
      {lamps && <CornerLamp light={lamps.light} />}
    </button>
  );
}

const PICTURES = { fetch: RefreshCw, pull: ArrowDownToLine, push: ArrowUpFromLine } as const;

/**
 * One button that always offers what makes sense next. The other two are in
 * its menu, so nothing is lost and nobody has to choose among three.
 */
export function SyncButton({ state }: { state: ProjectState }) {
  const { t } = useI18n();
  const { data, sync } = state;
  const [open, setOpen] = useState(false);
  const box = useRef<HTMLDivElement>(null);
  const menu = useId();
  const all = ['fetch', 'pull', 'push'] as const;
  const next = data?.behind && !sync.pull.disabledReason ? 'pull'
    : data?.ahead && !sync.push.disabledReason ? 'push' : 'fetch';
  // One button for all of them. Of two at once, a push matters more.
  const working = all.findLast((kind) => sync[kind].ring || sync[kind].busy) ?? next;
  const { label, title, going, ring, busy, disabledReason, onClick } = sync[working];

  useEffect(() => {
    if (!open) return;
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
  const isBusy = state.busy || ring !== undefined;
  useEffect(() => {
    if (!open) return;
    const entries = box.current!.querySelector('[role=menu]')!;
    if (!entries.contains(document.activeElement)) entries.querySelector<HTMLElement>('[role=menuitem]')?.focus();
  }, [open]);
  const onKeys = (event: KeyboardEvent) => {
    if (!open) return;
    const items = [...box.current!.querySelectorAll<HTMLElement>('[role=menuitem]')];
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
      <div className="joined glass" ref={lens}>
        <Btn
          icon={PICTURES[working]}
          ring={ring}
          // Nothing new to pull or push: on phones the icon says enough.
          className={working === 'fetch' ? 'calm' : ''}
          busy={busy}
          disabledReason={disabledReason}
          title={title ?? state.fetchState ?? label}
          aria-label={title}
          data-going={going}
          onClick={onClick}
        >
          {label}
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
          {all.map((kind) => (
            <SyncMenuItem
              key={kind}
              icon={PICTURES[kind]}
              label={sync[kind].label}
              reason={sync[kind].disabledReason ?? (isBusy ? t('sync.in_progress') : undefined)}
              onClick={() => {
                setOpen(false);
                sync[kind].onClick();
              }}
            />
          ))}
        </Lifted>
      )}
    </div>
  );
}

function SyncMenuItem({ icon, label, reason, onClick }: {
  icon: (typeof PICTURES)[keyof typeof PICTURES];
  label: string;
  reason?: string;
  onClick: () => void;
}) {
  const press = usePress({ disabledReason: reason, onClick });
  return <button type="button" role="menuitem" {...press}><Icon of={icon} />{label}</button>;
}
