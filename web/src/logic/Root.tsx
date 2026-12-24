import { useCallback, useEffect, useMemo, useState, type ComponentType, type ReactNode } from 'react';
import { api, type ApiError } from '../api/client';
import type { Project, Settings, Summary } from '../api/types';
import { browserLanguage, LanguageProvider } from '../i18n';
import { applyAppearance } from '../lib/appearance';
import { hasCommandKey } from '../lib/platform';
import { useResource } from '../lib/useResource';
import { Crash } from './Crash';
import type { OpenedFile } from './project';
import { ShellProvider, useShell } from './shell';

/** What an interface has to provide. Everything else is shared. */
export interface InterfaceParts {
  Main: ComponentType<{ workspace: Workspace }>;
  SignedOut: ComponentType;
  Problem: ComponentType<{ error: ApiError; onRetry?: () => void }>;
}

export type DialogName = 'add' | 'switch';

export interface Workspace {
  projects: Project[];
  sublimeMerge: boolean;
  /** `undefined` while the list is loading. */
  loaded: boolean;
  error: ApiError | undefined;
  reload: () => Promise<void>;
  summaries: Map<string, Summary>;
  project: Project | undefined;
  select: (id: string) => void;
  refresh: () => Promise<void>;
  dialog: DialogName | null;
  setDialog: (dialog: DialogName | null) => void;
  /** The file of the project that is open, if there is one. */
  file: OpenedFile | null;
  openFile: (path: string | null) => void;
  /** Project whose settings are open. */
  edited: Project | null;
  edit: (project: Project | null) => void;
}

interface Props {
  parts: InterfaceParts;
  start: Settings | ApiError;
  startProject: string | null;
}

export function Root({ parts, start, startProject }: Props) {
  const [settings, setSettings] = useState(start instanceof Error ? null : start);
  useEffect(() => {
    if (settings) applyAppearance(settings);
  }, [settings]);
  const { SignedOut, Problem } = parts;
  return (
    <LanguageProvider language={settings?.language ?? browserLanguage()}>
      {settings ? (
        <Crash Problem={Problem}>
          <Loaded parts={parts} settings={settings} onSettings={setSettings} startProject={startProject} />
        </Crash>
      ) : (start as ApiError).code === 'signed_out' ? (
        <SignedOut />
      ) : (
        <Problem error={start as ApiError} onRetry={() => location.reload()} />
      )}
    </LanguageProvider>
  );
}

const LAST_KEY = 'owo-last-project';

interface LoadedProps {
  parts: InterfaceParts;
  settings: Settings;
  onSettings: (settings: Settings) => void;
  startProject: string | null;
}

function Loaded({ parts, settings, onSettings, startProject }: LoadedProps) {
  const list = useResource(
    'projects',
    () => api.get<{ projects: Project[]; sublime_merge: boolean }>('/projects'),
    30_000,
  );
  const summaries = useResource('summaries', () => api.get<Summary[]>('/projects/summaries'), 20_000);
  const [selected, setSelected] = useState(startProject ?? localStorage.getItem(LAST_KEY));
  const [dialog, setDialog] = useState<DialogName | null>(null);
  const [edited, edit] = useState<Project | null>(null);
  /** One per project, so that coming back shows the same as before. */
  const [files, setFiles] = useState<Record<string, OpenedFile | null>>({});

  const { reload } = list;
  const { reload: reloadSummaries } = summaries;
  const refresh = useCallback(async () => {
    await Promise.all([reload(), reloadSummaries()]);
  }, [reload, reloadSummaries]);
  const select = useCallback((id: string) => {
    setSelected(id);
    localStorage.setItem(LAST_KEY, id);
  }, []);
  const byId = useMemo(() => new Map((summaries.data ?? []).map((item) => [item.id, item])), [summaries.data]);

  const projects = list.data?.projects ?? [];
  const project = projects.find((item) => item.id === selected) ?? projects[0];
  useEffect(() => {
    document.title = project?.name ?? 'OwO Git Agent';
  }, [project?.name]);

  const workspace: Workspace = {
    projects,
    sublimeMerge: list.data?.sublime_merge ?? false,
    loaded: list.data !== undefined,
    error: list.data ? undefined : list.error,
    reload,
    summaries: byId,
    project,
    select,
    refresh,
    file: (project && files[project.id]) ?? null,
    openFile: (path) => project && setFiles({ ...files, [project.id]: path === null ? null : { path, at: Date.now() } }),
    dialog,
    setDialog,
    edited,
    edit,
  };
  const { Main } = parts;
  return (
    <ShellProvider settings={settings} onSettings={onSettings} onProjectChanged={refresh}>
      <Shortcuts onSwitch={() => setDialog('switch')}>
        <Main workspace={workspace} />
      </Shortcuts>
    </ShellProvider>
  );
}

/** ⌘K or Ctrl+K switches projects, and ⌘, opens the settings as on a Mac. */
function Shortcuts({ onSwitch, children }: { onSwitch: () => void; children: ReactNode }) {
  const { openSettings } = useShell();
  useEffect(() => {
    const listen = (event: KeyboardEvent) => {
      if (!hasCommandKey(event) || event.shiftKey || event.altKey) return;
      const action = { k: onSwitch, p: onSwitch, ',': () => openSettings('general') }[event.key.toLowerCase()];
      if (!action) return;
      event.preventDefault();
      action();
    };
    addEventListener('keydown', listen);
    return () => removeEventListener('keydown', listen);
  }, [onSwitch, openSettings]);
  return children;
}
