import { Copy, RefreshCw, Settings2 } from 'lucide-react';
import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useState,
  type MouseEvent,
  type ReactNode,
} from 'react';
import { useI18n } from '../i18n';
import { toClipboard } from '../lib/clipboard';
import type { MenuEntry } from '../lib/menu';
import { shortcut } from '../lib/platform';
import { useShell } from './shell';

export interface OpenMenu {
  /** Read aloud, and shown as the first line: what the menu is about. */
  title: string;
  entries: MenuEntry[];
  x: number;
  y: number;
}

type Opener = (event: MouseEvent, title: string, entries: MenuEntry[], update?: Promise<MenuEntry[]>) => void;

const Context = createContext<{ menu: OpenMenu | null; open: Opener; close: () => void } | null>(null);

export function useMenu() {
  const value = useContext(Context);
  if (!value) throw new Error('MenuProvider is missing');
  return value;
}

/** Lines at the ends or next to each other say nothing. */
function tidy(entries: MenuEntry[]): MenuEntry[] {
  const kept = entries.filter((entry, at) => entry !== null || (at > 0 && entries[at - 1] !== null));
  while (kept.at(-1) === null) kept.pop();
  return kept;
}

/** Fields keep the menu of the system: it can paste, and this one cannot. */
const HAS_OWN_MENU = 'input, textarea, select, [contenteditable], .xterm, video, audio';

/**
 * Menus of this program instead of those of the browser. A row that has one
 * calls `open`. Everywhere else, a right click offers what is always useful.
 */
export function MenuProvider({ children }: { children: ReactNode }) {
  const { t } = useI18n();
  const { openSettings, notify } = useShell();
  const [menu, setMenu] = useState<OpenMenu | null>(null);
  const show = useCallback(
    (event: { clientX: number; clientY: number; target: EventTarget | null }, title: string, entries: MenuEntry[]) => {
      // The menu key has no place of its own, so the element gives one.
      const box = (event.target as Element | null)?.getBoundingClientRect();
      const pointer = event.clientX > 0 || event.clientY > 0;
      const next = {
        title,
        entries: tidy(entries),
        x: pointer ? event.clientX : (box?.left ?? 0) + 24,
        y: pointer ? event.clientY : (box?.bottom ?? 0),
      };
      setMenu(next);
      return next;
    },
    [],
  );
  const open = useCallback<Opener>(
    (event, title, entries, update) => {
      event.preventDefault();
      event.stopPropagation();
      const opened = show(event, title, entries);
      if (update) void update.then((next) => {
        setMenu((current) => current === opened ? { ...opened, entries: tidy(next) } : current);
      });
    },
    [show],
  );
  const close = useCallback(() => setMenu(null), []);

  useEffect(() => {
    const listen = (event: globalThis.MouseEvent) => {
      if (event.defaultPrevented || (event.target as Element).closest?.(HAS_OWN_MENU)) return;
      event.preventDefault();
      const selected = String(getSelection() ?? '').trim();
      const copy = async () => {
        await toClipboard(selected);
        notify({ tone: 'ok', title: t('menu.copied') });
      };
      show(event, 'OwO! Git Agent', [
        ...(selected ? [{ label: t('menu.copy'), icon: Copy, run: () => void copy() }, null] : []),
        { label: t('menu.reload'), icon: RefreshCw, run: () => location.reload() },
        { label: t('settings.title'), icon: Settings2, hint: shortcut(','), run: () => openSettings('general') },
      ]);
    };
    addEventListener('contextmenu', listen);
    return () => removeEventListener('contextmenu', listen);
  }, [show, notify, openSettings, t]);

  const value = useMemo(() => ({ menu, open, close }), [menu, open, close]);
  return <Context value={value}>{children}</Context>;
}
