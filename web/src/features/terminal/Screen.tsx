import { FitAddon } from '@xterm/addon-fit';
import { Terminal, type ITheme } from '@xterm/xterm';
import '@xterm/xterm/css/xterm.css';
import { ClipboardPaste, Copy, Eraser } from 'lucide-react';
import { useEffect, useRef } from 'react';
import { api } from '../../api/client';
import { useI18n } from '../../i18n';
import { toClipboard } from '../../lib/clipboard';
import { isMac, shortcut } from '../../lib/platform';
import { useMenu } from '../../logic/menu';
import { useShell } from '../../logic/shell';
import { typist } from '../../logic/terminals';
import { documentWithoutStyles, giveRows } from './styles';

const COLORS = ['black', 'red', 'green', 'yellow', 'blue', 'magenta', 'cyan', 'white'] as const;

/** The colours of the interface, so that both themes fit. */
function readTheme(element: HTMLElement): ITheme {
  const style = getComputedStyle(element);
  const color = (name: string) => style.getPropertyValue(`--term-${name}`).trim();
  const bright = (name: string) => `bright${name[0]!.toUpperCase()}${name.slice(1)}`;
  return {
    background: style.backgroundColor,
    foreground: style.color,
    cursor: style.color,
    selectionBackground: color('select'),
    ...Object.fromEntries(
      COLORS.flatMap((name) => [
        [name, color(name)],
        [bright(name), color(`${name}-bright`) || color(name)],
      ]),
    ),
  };
}

interface Props {
  /** Address of the terminal. */
  path: string;
  label: string;
  onEnd: () => void;
}

/** One shell. What it has written before is shown again after a reload. */
export default function Screen({ path, label, onEnd }: Props) {
  const { t } = useI18n();
  const { fail } = useShell();
  const menu = useMenu();
  const box = useRef<HTMLDivElement>(null);
  const terminal = useRef<Terminal | null>(null);
  const ended = useRef(onEnd);
  ended.current = onEnd;

  useEffect(() => {
    const element = box.current!;
    const style = getComputedStyle(element);
    const styles = documentWithoutStyles();
    const screen = new Terminal({
      documentOverride: styles.document,
      fontFamily: style.fontFamily,
      fontSize: Number.parseFloat(style.fontSize),
      theme: readTheme(element),
      cursorBlink: document.documentElement.dataset.motion === 'on',
      scrollback: 5000,
      // Read aloud what a program writes.
      screenReaderMode: false,
      minimumContrastRatio: 4.5,
    });
    terminal.current = screen;
    const fit = new FitAddon();
    screen.loadAddon(fit);
    screen.open(element);
    giveRows(screen, styles.document);
    const type = typist(`${path}/input`, fail);
    screen.onData(type);
    screen.onResize(({ cols, rows }) => void api.post(`${path}/size`, { columns: cols, rows }).catch(() => {}));
    screen.attachCustomKeyEventHandler((event) => {
      // Ctrl+C belongs to the program, so copying needs Shift, as elsewhere.
      const copies = isMac ? event.metaKey : event.ctrlKey && event.shiftKey;
      if (event.type === 'keydown' && copies && event.key.toLowerCase() === 'c' && screen.hasSelection()) {
        event.preventDefault();
        void toClipboard(screen.getSelection());
        return false;
      }
      // This one closes the panel again.
      return !(event.ctrlKey && event.key === '`');
    });
    fit.fit();
    screen.focus();

    const sizes = new ResizeObserver(() => {
      // Hidden: there is nothing to fit into.
      if (element.clientHeight > 0) fit.fit();
    });
    sizes.observe(element);
    const themes = new MutationObserver(() => {
      screen.options.theme = readTheme(element);
    });
    themes.observe(document.documentElement, { attributeFilter: ['data-theme'] });

    const reading = new AbortController();
    api
      .listen(`${path}/output`, (bytes) => screen.write(bytes), reading.signal)
      .then(() => !reading.signal.aborted && ended.current())
      .catch((error) => !reading.signal.aborted && fail(error));
    return () => {
      reading.abort();
      sizes.disconnect();
      themes.disconnect();
      screen.dispose();
      styles.remove();
    };
  }, [path]);

  const paste = async () => {
    try {
      terminal.current?.paste(await navigator.clipboard.readText());
    } catch {
      // The browser asks once, and the answer can be no.
      fail(new Error(t('terminal.paste_refused')));
    }
  };
  return (
    <div
      ref={box}
      className="terminal__screen"
      role="application"
      aria-label={label}
      onContextMenu={(event) =>
        menu.open(event, label, [
          {
            label: t('menu.copy'),
            icon: Copy,
            hint: isMac ? shortcut('C') : 'Ctrl+Shift+C',
            disabled: !terminal.current?.hasSelection(),
            run: () => void toClipboard(terminal.current!.getSelection()),
          },
          { label: t('menu.paste'), icon: ClipboardPaste, run: () => void paste() },
          null,
          { label: t('terminal.clear'), icon: Eraser, run: () => terminal.current?.clear() },
        ])
      }
    />
  );
}
