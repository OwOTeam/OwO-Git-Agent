import { Plus, Square } from 'lucide-react';
import { useState, type KeyboardEvent, type PointerEvent } from 'react';
import type { Project } from '../../api/types';
import { useI18n } from '../../i18n';
import { onTabKeys } from '../../lib/tabKeys';
import { useTerminals } from '../../logic/terminals';
import { useTools } from '../../logic/tools';
import { CloseButton } from '../../parts/CloseButton';
import { useKit } from '../../parts/kit';
import { part } from '../../parts/part';
import { useTabRow } from '../../parts/useTabRow';
import { ShellMenu } from './ShellMenu';
import './terminal.css';

// The library is large, and many people never open a terminal.
const Screen = part(() => import('./Screen'));

const KEY = 'owo-terminal-height';
const [LEAST, FIRST] = [140, 280];
const STEP = 24;

const limited = (height: number) => Math.round(Math.max(LEAST, Math.min(height, innerHeight * 0.75)));

/** A shell in the folder of the project, below the view it is used with. */
export function TerminalDock({ project, inert }: { project: Project; inert?: boolean }) {
  const { terminals, showTerminal } = useTools();
  if (!terminals.has(project.id)) return null;
  return <Dock project={project} inert={inert} onClose={() => showTerminal(project, false)} />;
}

function Dock({ project, inert, onClose }: { project: Project; inert?: boolean; onClose: () => void }) {
  const { t } = useI18n();
  const { Button, IconButton } = useKit();
  const { all, current, choose, add, close, base, busy, shells } = useTerminals(project, onClose);
  const tabs = useTabRow(current?.id ?? '');
  const [height, setHeight] = useState(() => limited(Number(localStorage.getItem(KEY)) || FIRST));
  const change = (next: number) => {
    setHeight(limited(next));
    localStorage.setItem(KEY, String(limited(next)));
  };
  const drag = (event: PointerEvent<HTMLDivElement>) => {
    const { currentTarget: handle, clientY, pointerId } = event;
    handle.setPointerCapture(pointerId);
    const move = (moved: globalThis.PointerEvent) => change(height + clientY - moved.clientY);
    handle.addEventListener('pointermove', move);
    handle.addEventListener('lostpointercapture', () => handle.removeEventListener('pointermove', move), {
      once: true,
    });
  };
  const onHandleKey = (event: KeyboardEvent) => {
    const step = { ArrowUp: STEP, ArrowDown: -STEP }[event.key];
    if (!step) return;
    event.preventDefault();
    change(height + step);
  };
  return (
    <section className="terminal" aria-label={t('terminal.title')} style={{ height }} inert={inert}>
      <div
        className="terminal__handle"
        role="separator"
        aria-orientation="horizontal"
        aria-label={t('terminal.height')}
        aria-valuenow={height}
        aria-valuemin={LEAST}
        aria-valuemax={Math.round(innerHeight * 0.75)}
        tabIndex={0}
        onPointerDown={drag}
        onKeyDown={onHandleKey}
      />
      <header className="terminal__bar">
        <div ref={tabs} className="terminal__tabs" role="tablist" aria-label={t('terminal.title')} onKeyDown={onTabKeys}>
          {all.map((terminal, at) => (
            <button
              key={terminal.id}
              type="button"
              role="tab"
              title={terminal.shell}
              aria-selected={terminal === current}
              tabIndex={terminal === current ? 0 : -1}
              onClick={() => choose(terminal.id)}
            >
              {t('terminal.shell_tab', { name: terminal.shell, number: at + 1 })}
            </button>
          ))}
        </div>
        <div className="terminal__new">
          <IconButton icon={Plus} label={t('terminal.new')} busy={busy} onClick={() => void add()} />
          {shells.length > 1 && <ShellMenu shells={shells} busy={busy} onChoose={(id) => void add(id)} />}
        </div>
        <span className="terminal__space" />
        {current && (
          <Button kind="caution" icon={Square} onClick={() => void close(current.id)}>
            {t('terminal.end')}
          </Button>
        )}
        <CloseButton label={t('terminal.hide')} onClick={onClose} />
      </header>
      {current && (
        <Screen
          key={current.id}
          path={`${base}/${current.id}`}
          label={`${t('terminal.title')} · ${project.name}`}
          onEnd={() => void close(current.id)}
        />
      )}
    </section>
  );
}
