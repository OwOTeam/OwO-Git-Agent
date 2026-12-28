import { FolderGit2, Plus } from 'lucide-react';
import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import { useI18n } from '../i18n';
import { useTrayCover } from '../lib/trayLeave';
import type { Workspace } from '../logic/Root';
import { useGuide } from '../logic/guide';
import { useLogoQuestion } from '../logic/logo';
import { useShell } from '../logic/shell';
import { useTakeover } from '../logic/takeover';
import { useFamily } from '../logic/trees';
import { ContextMenu } from '../features/ContextMenu';
import { DropArea } from '../features/DropArea';
import { Opening } from '../features/guide/Opening';
import { Takeover } from '../features/takeover/Takeover';
import { Thanks } from '../features/thanks/Thanks';
import { Tools } from '../features/tools/Tools';
import { LargeView } from '../features/preview/LargeView';
import { Restart } from '../features/Restart';
import { KitProvider } from '../parts/kit';
import { Alerts } from './Alerts';
import { land } from './focus';
import { Btn, Empty, Loading, Problem } from './kit';
import { LogoAlert } from './LogoAlert';
import { Notices } from './Notices';
import { fold } from './motion';
import { kit } from './partsKit';
import { AddPanel } from './panels/AddPanel';
import { ProjectPanel } from './panels/ProjectPanel';
import { SettingsPanel, SettingsTabs } from './panels/SettingsPanel';
import { ProjectFrame } from './ProjectFrame';
import { Sheet, SheetBody } from './Sheet';
import { Side } from './Side';
import { Spot } from './Spot';
import { SideToggle, Toolbar } from './Toolbar';

const SIDE_KEY = 'owo-side';
/** Below this only one side fits, and the sidebar covers the content. */
const NARROW = matchMedia('(max-width: 1023px)');
const WIDE = matchMedia('(min-width: 1180px)');

function useNarrow() {
  const [narrow, setNarrow] = useState(NARROW.matches);
  useEffect(() => {
    const change = () => setNarrow(NARROW.matches);
    NARROW.addEventListener('change', change);
    return () => NARROW.removeEventListener('change', change);
  }, []);
  return narrow;
}

export function Main({ workspace }: { workspace: Workspace }) {
  const { t } = useI18n();
  const { section, openSettings } = useShell();
  const guide = useGuide();
  const takeover = useTakeover();
  const narrow = useNarrow();
  const [side, setSide] = useState(WIDE.matches && localStorage.getItem(SIDE_KEY) !== 'off');
  const toggle = useRef<HTMLButtonElement>(null);
  const { projects, project, summaries, dialog, setDialog, edited, edit } = workspace;
  const family = useFamily();
  /** What is known about a project is known about its further folders. */
  const home = project && family.home(project);

  // The sidebar makes room by itself when the window gets narrow. Before the
  // next picture: it would cover the page for a moment, and the focus be lost.
  useLayoutEffect(() => {
    if (narrow) setSide(false);
  }, [narrow]);
  const covers = side && narrow;
  const changeSide = (open: boolean) => {
    if (!narrow) {
      localStorage.setItem(SIDE_KEY, open ? 'on' : 'off');
      fold(() => setSide(open));
      return;
    }
    // Lying over the page, it slides by itself. The list covers the button that
    // opened it, and the other way round.
    setSide(open);
    requestAnimationFrame(() => land([open ? document.querySelector('.side input') : toggle.current], true));
  };
  useEffect(() => {
    if (!covers) return;
    const listen = (event: KeyboardEvent) => {
      if (event.key === 'Escape' && !document.querySelector('dialog[open]')) changeSide(false);
    };
    addEventListener('keydown', listen);
    return () => removeEventListener('keydown', listen);
  });

  useTrayCover(covers, () => changeSide(false));
  const panel = section ? 'settings' : dialog === 'add' ? 'add' : edited ? 'project' : null;
  const closePanel = () => {
    openSettings(null);
    setDialog(null);
    edit(null);
  };
  useEffect(() => {
    if (panel && narrow) setSide(false);
  }, [panel, narrow]);

  const covered = covers || panel !== null;
  const sideToggle = <SideToggle ref={toggle} open={side} onToggle={() => changeSide(!side)} />;
  const shared = { covered, sideToggle };
  const logoQuestion = useLogoQuestion(project);
  return (
    <KitProvider value={kit}>
      <a className="skip" href="#main">
        {t('common.skip')}
      </a>
      <div className="app" data-side={side ? 'on' : 'off'} data-right="doc" data-split={project ? undefined : 'off'}>
        <Side
          projects={projects}
          summaries={summaries}
          standings={workspace.standings}
          selected={project?.id ?? null}
          inert={panel !== null}
          onSelect={(id) => {
            workspace.select(id);
            if (narrow) changeSide(false);
          }}
          project={project}
          file={workspace.file?.path}
          onOpenFile={(path) => {
            workspace.openFile(path);
            if (narrow) changeSide(false);
          }}
          onAdd={() => setDialog('add')}
          onEdit={edit}
          onChanged={workspace.refresh}
          onClose={() => changeSide(false)}
        />
        <div className="scrim" onClick={() => changeSide(false)} />
        {project ? (
          <ProjectFrame
            key={project.id}
            project={project}
            summary={summaries.get(home!.id)}
            standing={workspace.standings.get(home!.id)}
            onChanged={workspace.refresh}
            file={workspace.file}
            onCloseFile={() => workspace.openFile(null)}
            {...shared}
          />
        ) : (
          <div className="work">
            <Toolbar inert={covered} start={sideToggle} />
            <div className="body" inert={covered}>
              <main className="left on-white" id="main" tabIndex={-1}>
                <div className="pane scroll stack">
                  {workspace.error && <Problem error={workspace.error} onRetry={workspace.reload} />}
                  {!workspace.loaded && !workspace.error && <Loading />}
                  {workspace.loaded && (
                    <Empty heading icon={FolderGit2} title={t('welcome.title')}>
                      <p className="muted">{t(workspace.sublimeMerge ? 'welcome.sublime' : 'welcome.text')}</p>
                      <Btn icon={Plus} onClick={() => setDialog('add')}>
                        {t('sidebar.add')}
                      </Btn>
                    </Empty>
                  )}
                </div>
              </main>
            </div>
          </div>
        )}
        <Sheet
          open={panel}
          titles={{
            settings: t('settings.title'),
            add: t('add.title'),
            project: edited?.name ?? '',
          }}
          bar={panel === 'settings' && <SettingsTabs />}
          saves={panel !== 'settings'}
          onClose={closePanel}
          fallback={toggle}
        >
          {panel === 'settings' && (
            <SheetBody>
              <SettingsPanel list={workspace} />
            </SheetBody>
          )}
          {panel === 'add' && (
            <AddPanel
              sublimeMerge={workspace.sublimeMerge}
              onClose={closePanel}
              onAdded={(added) => {
                void workspace.refresh();
                workspace.select(added[0]!.id);
                closePanel();
              }}
            />
          )}
          {panel === 'project' && edited && (
            <SheetBody>
              <ProjectPanel
                key={edited.id}
                project={edited}
                groups={[...new Set(projects.map((item) => item.group).filter(Boolean))]}
                onClose={closePanel}
                onChanged={workspace.refresh}
              />
            </SheetBody>
          )}
        </Sheet>
        <Notices />
      </div>
      {dialog === 'switch' && (
        <Spot projects={projects} onSelect={workspace.select} onClose={() => setDialog(null)} />
      )}
      {/* What it opens, such as the check for secrets, lies above it and so comes after it. */}
      <Takeover workspace={workspace} />
      <Tools />
      {workspace.loaded && (
        <Opening
          projects={projects}
          sublimeMerge={workspace.sublimeMerge}
          onAdded={(added) => {
            void workspace.refresh();
            workspace.select(added[0]!.id);
          }}
        >
          {logoQuestion && !dialog && !panel && !guide.page && !takeover.current && <LogoAlert question={logoQuestion} />}
        </Opening>
      )}
      <Alerts />
      <Thanks />
      <ContextMenu />
      <DropArea workspace={workspace} />
      <LargeView />
      <Restart />
    </KitProvider>
  );
}
