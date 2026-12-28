import { FolderGit2, Plus } from 'lucide-react';
import { useState } from 'react';
import { useI18n } from '../i18n';
import { useMedia } from '../lib/useMedia';
import { endsBars } from '../lib/windows';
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
import { AddProjects } from './components/AddProjects';
import { Notices } from './components/Notices';
import { ProjectDialog } from './components/ProjectDialog';
import { QuickSwitcher } from './components/QuickSwitcher';
import { SettingsDialog } from './components/SettingsDialog';
import { Sidebar, SidebarButton } from './components/Sidebar';
import { Button, Empty, Loading, Problem } from './components/ui';
import { LogoDialog } from './components/LogoDialog';
import { useCover } from './cover';
import { kit } from './kit';
import { ProjectView } from './views/ProjectView';

const FOLDED_KEY = 'owo-sidebar-folded';

export function Main({ workspace }: { workspace: Workspace }) {
  const { t } = useI18n();
  const { section, openSettings } = useShell();
  const guide = useGuide();
  const takeover = useTakeover();
  /** The project list as a drawer on narrow screens. */
  const [drawer, setDrawer] = useState(false);
  const covered = useMedia('(max-width: 860px)') && drawer;
  useCover(covered, '.shell--drawer .sidebar', '.only-narrow', () => setDrawer(false));
  const [folded, setFolded] = useState(localStorage.getItem(FOLDED_KEY) === 'yes');
  const { projects, project, summaries, dialog, setDialog, edited, edit } = workspace;
  const family = useFamily();
  /** What is known about a project is known about its further folders. */
  const home = project && family.home(project);
  const fold = (next: boolean) => {
    setFolded(next);
    localStorage.setItem(FOLDED_KEY, next ? 'yes' : 'no');
  };
  const close = () => setDialog(null);

  const logoQuestion = useLogoQuestion(project);
  return (
    <KitProvider value={kit}>
      <a className="skip-link" href="#main-content" inert={covered}>
        {t('common.skip')}
      </a>
      <div className={`shell ${drawer ? 'shell--drawer' : ''} ${folded ? 'shell--folded' : ''}`}>
        <Sidebar
          projects={projects}
          summaries={summaries}
          standings={workspace.standings}
          selected={project?.id ?? null}
          folded={folded && !drawer}
          onFold={fold}
          onSelect={(id) => {
            workspace.select(id);
            setDrawer(false);
          }}
          project={project}
          file={workspace.file?.path}
          onOpenFile={(path) => {
            workspace.openFile(path);
            setDrawer(false);
          }}
          onAdd={() => setDialog('add')}
          onEdit={edit}
          onChanged={workspace.refresh}
        />
        {drawer && (
          <button type="button" className="shade" aria-label={t('sidebar.close')} onClick={() => setDrawer(false)} />
        )}
        {project ? (
          <ProjectView
            key={project.id}
            project={project}
            summary={summaries.get(home!.id)}
            standing={workspace.standings.get(home!.id)}
            onChanged={workspace.refresh}
            file={workspace.file}
            onCloseFile={() => workspace.openFile(null)}
            onMenu={() => setDrawer(true)}
            covered={covered}
          />
        ) : (
          <main className="center" id="main-content" ref={endsBars} data-content tabIndex={-1} inert={covered}>
            <SidebarButton onOpen={() => setDrawer(true)} />
            {workspace.error && <Problem error={workspace.error} onRetry={workspace.reload} />}
            {!workspace.loaded && !workspace.error && <Loading />}
            {workspace.loaded && (
              <Empty heading icon={FolderGit2} title={t('welcome.title')}>
                <p className="muted">{t(workspace.sublimeMerge ? 'welcome.sublime' : 'welcome.text')}</p>
                <Button icon={Plus} onClick={() => setDialog('add')}>
                  {t('sidebar.add')}
                </Button>
              </Empty>
            )}
          </main>
        )}
      </div>
      {dialog === 'add' && (
        <AddProjects
          sublimeMerge={workspace.sublimeMerge}
          onClose={close}
          onAdded={(added) => {
            void workspace.refresh();
            workspace.select(added[0]!.id);
            close();
          }}
        />
      )}
      {dialog === 'switch' && <QuickSwitcher projects={projects} onSelect={workspace.select} onClose={close} />}
      {edited && (
        <ProjectDialog
          project={edited}
          groups={[...new Set(projects.map((item) => item.group).filter(Boolean))]}
          onClose={() => edit(null)}
          onChanged={workspace.refresh}
        />
      )}
      {section && <SettingsDialog list={workspace} section={section} onSection={openSettings} onClose={() => openSettings(null)} />}
      {/* What it opens, such as the check for secrets, lies above it and so comes after it. */}
      <Takeover workspace={workspace} />
      <Tools projects={projects} />
      {workspace.loaded && (
        <Opening
          projects={projects}
          sublimeMerge={workspace.sublimeMerge}
          onAdded={(added) => {
            void workspace.refresh();
            workspace.select(added[0]!.id);
          }}
        >
          {logoQuestion && !dialog && !edited && !section && !guide.page && !takeover.current && <LogoDialog question={logoQuestion} />}
        </Opening>
      )}
      <Notices />
      <Thanks />
      <ContextMenu />
      <DropArea workspace={workspace} />
      <LargeView />
      <Restart />
    </KitProvider>
  );
}
