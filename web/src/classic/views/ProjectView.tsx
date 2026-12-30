import {
  ArrowDownToLine,
  ArrowUpFromLine,
  BookOpen,
  Ellipsis,
  FileCode,
  FileDiff,
  GitBranch,
  GitFork,
  History,
  RefreshCw,
  SquareKanban,
  SquareTerminal,
  MessageCircle,
  TriangleAlert,
  type LucideIcon,
} from 'lucide-react';
import { Fragment, useRef, useState } from 'react';
import type { Project, Standing, Status, Summary } from '../../api/types';
import { useI18n } from '../../i18n';
import { onTabKeys } from '../../lib/tabKeys';
import { useMedia } from '../../lib/useMedia';
import { endsBars } from '../../lib/windows';
import type { SyncButton as SyncState } from '../../logic/syncButtons';
import { splitTabs, useOperation, useProject, type OpenedFile, type Tab } from '../../logic/project';
import { FileView } from '../../features/files/FileView';
import { GitHubView } from '../../features/github/GitHubView';
import { MoreViews } from '../../features/MoreViews';
import { LeakBar } from '../../features/leaks/LeakBar';
import { SubmoduleBar, SubmoduleMark } from '../../features/submodules/SubmoduleBar';
import { FirstCommitHint } from '../../features/takeover/Entries';
import { WaitingTasks } from '../../features/tasks/WaitingTasks';
import { TreeMark } from '../../features/trees/Trees';
import { WikiView } from '../../features/wiki/WikiView';
import { useTools } from '../../logic/tools';
import { useOpenAssistant } from '../../logic/openAssistant';
import { useFamily } from '../../logic/trees';
import { useBrings } from '../../parts/useBrings';
import { useTabBreaks } from '../../parts/useTabBreaks';
import { useTabRow } from '../../parts/useTabRow';
import { ProjectLogo } from '../../features/pictures';
import { TerminalDock } from '../../features/terminal/Dock';
import { StandingTags } from '../../parts/Standing';
import { Assistant } from '../components/Assistant';
import { IntegrateDialog } from '../components/IntegrateDialog';
import { SidebarButton } from '../components/Sidebar';
import { Badge, Button, Loading, Problem } from '../components/ui';
import { useCover } from '../cover';
import { BoardView } from './BoardView';
import { BranchesView } from './BranchesView';
import { ChangesView } from './ChangesView';
import { ConflictsView } from './ConflictsView';
import { HistoryView } from './HistoryView';

const ICONS: Record<Tab, LucideIcon> = {
  conflicts: TriangleAlert,
  changes: FileDiff,
  history: History,
  branches: GitBranch,
  file: FileCode,
  board: SquareKanban,
  wiki: BookOpen,
  github: GitFork,
};

interface Props {
  project: Project;
  summary: Summary | undefined;
  standing: Standing | undefined;
  onChanged: () => Promise<void>;
  onMenu: () => void;
  /** The project list lies over it. */
  covered: boolean;
  file: OpenedFile | null;
  onCloseFile: () => void;
}

export function ProjectView({ project, summary, standing, onChanged, onMenu, covered, file, onCloseFile }: Props) {
  const { t } = useI18n();
  const [assistant, setAssistant] = useState(false);
  useOpenAssistant(project.id, () => setAssistant(true));
  const state = useProject(project, summary, onChanged, file);
  const phone = useMedia('(max-width: 649px)');
  const { first, more } = phone ? splitTabs(state.tabs) : { first: state.tabs, more: [] };
  const { status, data, refresh, tab, setTab } = state;
  const waiting = state.count('board');
  const { terminals, showTerminal } = useTools();
  // The board and the tasks are the same in every folder.
  const home = useFamily().home(project);
  const typing = terminals.has(project.id);
  const row = useTabRow(tab);
  const tabs = useRef<HTMLDivElement>(null);
  const breaks = useTabBreaks(tabs, assistant && !phone ? '.tabs--main' : null, first.join());
  const brings = useBrings(`${tab} ${typing} ${assistant}`);
  const over = useMedia('(max-width: 1180px)') && assistant && !covered;
  useCover(over, '.assistant', '[data-tour=ask]', () => setAssistant(false));
  return (
    <div className={`project ${assistant ? 'project--assistant' : ''}`} inert={covered} onClickCapture={brings}>
      {/* On a phone the assistant covers all of it. Elsewhere a part stays in sight, and in use. */}
      <div className="project__main" inert={assistant && phone}>
        <header className="topbar">
          <SidebarButton onOpen={onMenu} />
          <ProjectLogo project={project} size={28} />
          <h1 title={project.path}>{project.name}</h1>
          <TreeMark project={project} />
          <SubmoduleMark project={project} status={data} />
          {standing && <StandingTags standing={standing} />}
          {data && (
            <button type="button" className="branch-button" onClick={() => setTab('branches')}>
              <GitBranch size={16} aria-hidden />
              <span className="mono">{state.branchName}</span>
              {data.upstream && <span className="muted">→ {data.upstream}</span>}
            </button>
          )}
          <div className="topbar__actions">
            <div className="inline" data-tour="sync">
              <SyncButton icon={RefreshCw} of={state.sync.fetch} title={state.fetchState} />
              <SyncButton icon={ArrowDownToLine} of={state.sync.pull} />
              <SyncButton icon={ArrowUpFromLine} of={state.sync.push} />
            </div>
            <Button
              icon={SquareTerminal}
              aria-pressed={typing}
              data-tour="terminal"
              onClick={() => showTerminal(project, !typing)}
            >
              {t('terminal.title')}
            </Button>
            <Button icon={MessageCircle} data-tour="ask" aria-pressed={assistant} onClick={() => setAssistant(!assistant)}>
              {t('assistant.short')}
            </Button>
          </div>
        </header>
        <LeakBar project={project} summary={summary} />
        <SubmoduleBar project={project} status={data} />
        {data?.operation && <OperationBar project={project} status={data} refresh={refresh} />}
        {/* Along the top on wide screens, along the bottom on phones. */}
        <div ref={row} className="tabs tabs--main">
          <div ref={tabs} className="tab-set" role="tablist" aria-label={project.name} onKeyDown={onTabKeys}>
          {first.map((name, index) => {
            const Icon = ICONS[name];
            const count = state.count(name);
            return (
              <Fragment key={name}>
                {breaks.includes(index) && <br aria-hidden />}
                <button
                  type="button"
                  role="tab"
                  id={`tab-${name}`}
                  data-tour={`view-${name}`}
                  tabIndex={name === tab || (name === first[0] && !first.includes(tab)) ? 0 : -1}
                  aria-selected={name === tab}
                  aria-controls="main-content"
                  // The whole name does not fit under the icon.
                  aria-label={phone && name === 'branches' ? t('tab.branches') : undefined}
                  aria-description={name === 'board' && waiting ? t('task.waiting_count', { count: waiting }) : undefined}
                  onClick={() => setTab(name)}
                >
                  <Icon size={20} aria-hidden />
                  <span>{t(phone && name === 'branches' ? 'branch.title' : `tab.${name}`)}</span>
                  {name === 'board' ? <WaitingTasks count={waiting} /> :
                    count > 0 && <Badge tone={name === 'conflicts' ? 'warning' : 'plain'}>{count}</Badge>}
                </button>
              </Fragment>
            );
          })}
          </div>
          {more.length > 0 && (
            <MoreViews tabs={more} current={more.includes(tab) ? tab : null} icons={ICONS} other={Ellipsis} onChoose={setTab} waiting={waiting} />
          )}
        </div>
        <main id="main-content" ref={endsBars} data-content role="tabpanel" aria-label={t(`tab.${tab}`)} className="content" tabIndex={-1}>
          {status.error && !data && <Problem error={status.error} onRetry={status.reload} />}
          {status.loading && <Loading />}
          {data && tab === 'conflicts' && <ConflictsView project={project} status={data} refresh={refresh} />}
          {data && tab === 'changes' && <FirstCommitHint project={project} status={data} />}
          {data && tab === 'changes' && <ChangesView project={project} status={data} refresh={refresh} />}
          {data && tab === 'history' && <HistoryView project={project} status={data} />}
          {data && tab === 'branches' && (
            <BranchesView project={project} status={data} refresh={refresh} sync={state.sync} onIntegrate={state.setSource} />
          )}
          {data && tab === 'file' && file && (
            <FileView key={file.path} project={project} path={file.path} heading={file.heading} onClose={onCloseFile} />
          )}
          {data && tab === 'board' && <BoardView key={home.id} project={home} parts={state.boardParts} taskList={state.taskList} onChanged={onChanged} />}
          {data && tab === 'wiki' && <WikiView project={project} status={data} refresh={refresh} onChanged={onChanged} />}
          {data && tab === 'github' && <GitHubView project={project} status={data} refresh={refresh} />}
        </main>
        <TerminalDock project={project} />
      </div>
      {assistant && <Assistant project={project} onClose={() => setAssistant(false)} />}
      {state.source && (
        <IntegrateDialog
          project={project}
          source={state.source}
          onClose={() => state.setSource(null)}
          onDone={refresh}
        />
      )}
    </div>
  );
}

interface SyncButtonProps {
  icon: LucideIcon;
  of: SyncState;
  title?: string;
}

function SyncButton({ icon, of, title }: SyncButtonProps) {
  return (
    <Button
      icon={icon}
      ring={of.ring}
      busy={of.busy}
      disabledReason={of.disabledReason}
      title={of.title ?? title}
      aria-label={of.title}
      data-going={of.going}
      onClick={of.onClick}
    >
      {of.label}
    </Button>
  );
}

/** Stays visible while a merge or rebase waits, so it cannot be forgotten. */
function OperationBar({ project, status, refresh }: { project: Project; status: Status; refresh: () => Promise<void> }) {
  const { t } = useI18n();
  const operation = useOperation(project, status, refresh);
  return (
    <div className="operation" role="status">
      <TriangleAlert size={18} aria-hidden />
      <p>
        <strong>{operation.title}</strong> {operation.progress} · {operation.state}
      </p>
      <div className="inline">
        <Button tone="remove" busy={operation.busy === 'abort'} onClick={operation.abort}>
          {t('operation.abort')}
        </Button>
        {operation.canSkip && (
          <Button busy={operation.busy === 'skip'} onClick={operation.skip}>
            {t('operation.skip')}
          </Button>
        )}
        <Button
          tone="primary"
          disabled={operation.left > 0}
          busy={operation.busy === 'continue'}
          onClick={operation.proceed}
        >
          {operation.finish}
        </Button>
      </div>
    </div>
  );
}
