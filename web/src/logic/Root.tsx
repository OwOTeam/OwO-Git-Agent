import { useCallback, useEffect, useMemo, useRef, useState, type ComponentType, type ReactNode } from 'react';
import { api, type ApiError } from '../api/client';
import type { Part } from '../api/submodules';
import type { Tree } from '../api/trees';
import type { Project, Settings, Standing, Summary } from '../api/types';
import { browserLanguage, LanguageProvider } from '../i18n';
import { applyAppearance } from '../lib/appearance';
import { watchHands } from '../lib/byHand';
import { desktop } from '../lib/desktop';
import { useChanged, useHostingChanged } from '../lib/changed';
import { pressOnce } from '../lib/heldKeys';
import { startMarquees } from '../lib/marquee';
import { hasCommandKey } from '../lib/platform';
import { useResource } from '../lib/useResource';
import { windowTitle } from '../lib/version';
import { Crash } from './Crash';
import { DesktopLink } from './desktop';
import { GuideProvider } from './guide';
import { LampsProvider } from './lamps';
import { useChatProjects } from './openAssistant';
import { OpenFileProvider } from './openFile';
import { PaceWarnings } from './pace';
import { ReserveWarnings } from './reserve';
import { PlanProvider } from './plans';
import { QuotaProvider } from './quota';
import { LargeViewProvider } from './largeView';
import { MenuProvider } from './menu';
import type { OpenedFile } from './project';
import { ShellProvider, useShell } from './shell';
import { TransfersProvider } from './transfers';
import { RequestOffer, RequestsProvider } from './requests';
import { PackOffer } from './skillPack';
import { StarPrompt } from './star';
import { TakeoverProvider } from './takeover';
import { ThanksProvider } from './thanks';
import { ToolsProvider, useTools } from './tools';
import { FamilyProvider } from './trees';
import { FindProvider } from './find';
import { UpdateProvider } from './update';
import { VisitsProvider } from './visits';

/** What an interface has to provide. Everything else is shared. */
export interface InterfaceParts {
  Main: ComponentType<{ workspace: Workspace }>;
  SignedOut: ComponentType;
  Problem: ComponentType<{ error: ApiError; onRetry?: () => void }>;
  /** The strip along the top of the desktop window. */
  WindowBar: ComponentType;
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
  /** Only projects on GitHub, and only while signed in there. */
  standings: Map<string, Standing>;
  /** Also a further folder of a project, which is not in the list above. */
  project: Project | undefined;
  select: (id: string) => void;
  refresh: () => Promise<void>;
  dialog: DialogName | null;
  setDialog: (dialog: DialogName | null) => void;
  /** The file of the project that is open, if there is one. */
  file: OpenedFile | null;
  openFile: (path: string | null, heading?: string) => void;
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
  const { SignedOut, Problem, WindowBar } = parts;
  return (
    <LanguageProvider language={settings?.language ?? browserLanguage()}>
      {desktop && <WindowBar />}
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
const NO_TREES: Tree[] = [];
const NO_PARTS: Part[] = [];

interface LoadedProps {
  parts: InterfaceParts;
  settings: Settings;
  onSettings: (settings: Settings) => void;
  startProject: string | null;
}

function Loaded({ parts, settings, onSettings, startProject }: LoadedProps) {
  const list = useResource(
    'projects',
    () => api.get<{ projects: Project[]; trees: Tree[]; parts: Part[]; sublime_merge: boolean }>('/projects'),
    30_000,
  );
  const summaries = useResource('summaries', () => api.get<Summary[]>('/projects/summaries'), 20_000);
  // Rarely changes. Without a connection, the marks are simply missing.
  const standings = useResource('standings', () => api.get<Standing[]>('/projects/standings'), 600_000);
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
  useChanged(null, reloadSummaries);
  useEffect(startMarquees, []);
  useEffect(watchHands, []);
  useEffect(pressOnce, []);
  const select = useCallback((id: string) => {
    setSelected(id);
    localStorage.setItem(LAST_KEY, id);
  }, []);
  const byId = useMemo(() => new Map((summaries.data ?? []).map((item) => [item.id, item])), [summaries.data]);

  const whose = useMemo(() => new Map((standings.data ?? []).map((item) => [item.id, item])), [standings.data]);

  const projects = list.data?.projects ?? [];
  const trees = list.data?.trees ?? NO_TREES;
  const ofOthers = list.data?.parts ?? NO_PARTS;
  const folders = useMemo(() => [...(list.data?.projects ?? []), ...trees.map((tree) => tree.project)], [list.data, trees]);
  useChatProjects(projects, trees, select);
  // A project that was just added is not in the answer yet.
  const { reload: reloadStandings } = standings;
  useEffect(() => {
    if (projects.length) void reloadStandings();
  }, [projects.length, reloadStandings]);
  useHostingChanged(reloadStandings);
  const parent = useRef<string>(undefined);
  const tree = trees.find((item) => item.project.id === selected);
  const find = (id: string | null | undefined) => projects.find((item) => item.id === id);
  // If its folder is gone, the project of a tree is the next best thing.
  const project = find(selected) ?? tree?.project ?? find(parent.current) ?? projects[0];
  useEffect(() => {
    if (tree) parent.current = tree.parent;
  }, [tree]);
  useEffect(() => {
    document.title = windowTitle(project?.name);
  }, [project?.name]);

  const workspace: Workspace = {
    projects,
    sublimeMerge: list.data?.sublime_merge ?? false,
    loaded: list.data !== undefined,
    error: list.data ? undefined : list.error,
    reload,
    summaries: byId,
    standings: whose,
    project,
    select,
    refresh,
    file: (project && files[project.id]) ?? null,
    openFile: (path, heading) =>
      project && setFiles({ ...files, [project.id]: path === null ? null : { path, at: Date.now(), heading } }),
    dialog,
    setDialog,
    edited,
    edit,
  };
  const { Main } = parts;
  return (
    <ShellProvider settings={settings} onSettings={onSettings} onProjectChanged={refresh}>
      <FindProvider>
      <FamilyProvider projects={projects} trees={trees} parts={ofOthers} open={project} select={select}>
        <TransfersProvider projects={folders} summaries={summaries.data}>
        <MenuProvider>
          <ToolsProvider>
            <GuideProvider>
              <Shortcuts project={project} onSwitch={() => setDialog('switch')}>
                <UpdateProvider>
                  <QuotaProvider>
                    <PlanProvider>
                      <PaceWarnings />
                      <ReserveWarnings />
                      <RequestsProvider>
                        <VisitsProvider>
                          <LampsProvider projects={projects}>
                            {desktop && <DesktopLink workspace={workspace} />}
                            <PackOffer project={project} />
                            <RequestOffer />
                            <StarPrompt />
                            <OpenFileProvider value={workspace.openFile}>
                              <LargeViewProvider>
                                <TakeoverProvider>
                                  <ThanksProvider>
                                    <Main workspace={workspace} />
                                  </ThanksProvider>
                                </TakeoverProvider>
                              </LargeViewProvider>
                            </OpenFileProvider>
                          </LampsProvider>
                        </VisitsProvider>
                      </RequestsProvider>
                    </PlanProvider>
                  </QuotaProvider>
                </UpdateProvider>
              </Shortcuts>
            </GuideProvider>
          </ToolsProvider>
        </MenuProvider>
        </TransfersProvider>
      </FamilyProvider>
      </FindProvider>
    </ShellProvider>
  );
}

interface ShortcutsProps {
  project: Project | undefined;
  onSwitch: () => void;
  children: ReactNode;
}

/**
 * ⌘K or Ctrl+K switches projects, and ⌘, opens the settings as on a Mac.
 * Ctrl+` shows the terminal, as in editors.
 */
function Shortcuts({ project, onSwitch, children }: ShortcutsProps) {
  const { openSettings } = useShell();
  const { terminals, showTerminal } = useTools();
  useEffect(() => {
    const listen = (event: KeyboardEvent) => {
      if (event.key === '`' && event.ctrlKey && project) {
        event.preventDefault();
        showTerminal(project, !terminals.has(project.id));
        return;
      }
      // In the terminal, Ctrl+K and others belong to the shell.
      if ((event.target as Element).closest?.('.xterm')) return;
      if (!hasCommandKey(event) || event.shiftKey || event.altKey) return;
      const action = { k: onSwitch, p: onSwitch, ',': () => openSettings('general') }[event.key.toLowerCase()];
      if (!action) return;
      event.preventDefault();
      action();
    };
    addEventListener('keydown', listen);
    return () => removeEventListener('keydown', listen);
  }, [project, onSwitch, openSettings, terminals, showTerminal]);
  return children;
}
