import {
  BookOpen,
  ChevronLeft,
  Ellipsis,
  FileCode,
  FileDiff,
  GitBranch,
  GitFork,
  History,
  MessageCircle,
  SquareKanban,
  SquareTerminal,
  TriangleAlert,
  type LucideIcon,
} from 'lucide-react';
import { useCallback, useEffect, useLayoutEffect, useState, type ReactNode } from 'react';
import type { Project, Standing, Summary } from '../api/types';
import { useI18n } from '../i18n';
import { TerminalDock } from '../features/terminal/Dock';
import { onTabKeys } from '../lib/tabKeys';
import { useOpenAssistant } from '../logic/openAssistant';
import { FileView } from '../features/files/FileView';
import { GitHubView } from '../features/github/GitHubView';
import { LeakBar } from '../features/leaks/LeakBar';
import { SubmoduleBar, SubmoduleMark } from '../features/submodules/SubmoduleBar';
import { FirstCommitHint } from '../features/takeover/Entries';
import { WaitingTasks } from '../features/tasks/WaitingTasks';
import { TreeMark } from '../features/trees/Trees';
import { WikiView } from '../features/wiki/WikiView';
import { useOpenDesks } from '../logic/openDesks';
import { useHandover } from '../logic/handover';
import { splitTabs, useProject, type OpenedFile, type Tab } from '../logic/project';
import { useTools } from '../logic/tools';
import { useFamily } from '../logic/trees';
import { StandingTags, StandingWords } from '../parts/Standing';
import { useBrings } from '../parts/useBrings';
import { Bar } from './Bar';
import { Columns } from './Columns';
import { FrameProvider } from './frame';
import { Btn, Icon, IconBtn, Loading, Problem } from './kit';
import { BoardPane } from './panes/BoardPane';
import { BranchesPane } from './panes/BranchesPane';
import { ChangesPane } from './panes/ChangesPane';
import { ConflictsPane } from './panes/ConflictsPane';
import { HistoryPane } from './panes/HistoryPane';
import { Waiting } from './panes/Waiting';
import { MoreViews } from '../features/MoreViews';
import { SyncButton, Toolbar, Views } from './Toolbar';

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
  covered: boolean;
  file: OpenedFile | null;
  onCloseFile: () => void;
  sideToggle: ReactNode;
}

export function ProjectFrame({ project, summary, standing, onChanged, covered, sideToggle, file, onCloseFile }: Props) {
  const { t } = useI18n();
  const state = useProject(project, summary, onChanged, file);
  const { terminals, showTerminal } = useTools();
  // The board and the tasks are the same in every folder.
  const home = useFamily().home(project);
  const typing = terminals.has(project.id);
  const [asking, setAsking] = useState(false);
  /** Which side is visible where only one fits. */
  const [see, setSee] = useState<'left' | 'right'>('left');
  const { status, data, refresh, tab, tabs, boardParts, taskList } = state;
  const brings = useBrings(`${tab} ${typing} ${asking}`);

  const { source, setTab, setSource } = state;
  // A pull that needs a decision leads to the branch it is about.
  useEffect(() => {
    if (source) setTab('branches');
  }, [source, setTab]);
  // Every view starts with its list, also when conflicts bring theirs to the
  // front. Only a decision starts with what has to be decided.
  useLayoutEffect(() => {
    setAsking(false);
    setSee(tab === 'branches' && source ? 'right' : 'left');
    // Choosing another branch in the list must not count as a new view.
  }, [tab, boardParts.part]);
  const showLeft = useCallback(() => {
    setAsking(false);
    setSee('left');
  }, []);
  // The board can be open already, below a conversation that covers it.
  useOpenDesks(home.id, showLeft);
  useHandover(home.id, showLeft);
  useOpenAssistant(project.id, () => {
    setAsking(true);
    setSee('left');
  });
  const go = (next: Tab) => {
    if (next !== 'branches') setSource(null);
    setTab(next);
    showLeft();
  };
  const options = tabs.map((name) => ({ id: name, label: t(`tab.${name}`), count: state.count(name) }));
  const waiting = state.count('board');
  const topOptions = options.map((option) => option.id === 'board' ? {
    ...option,
    count: 0,
    label: <>{option.label}<WaitingTasks count={waiting} /></>,
    description: waiting ? t('task.waiting_count', { count: waiting }) : undefined,
  } : option);
  const { first, more } = splitTabs(tabs);
  const common = data && { project, status: data, refresh };

  return (
    <div className="work" data-see={see} onClickCapture={brings}>
      <div className="stage">
        <Toolbar
          inert={covered}
          below={
            <>
              <LeakBar project={project} summary={summary} />
              <SubmoduleBar project={project} status={data} />
            </>
          }
          start={
            <>
              {sideToggle}
              {see === 'right' && (
                <IconBtn icon={ChevronLeft} label={t('common.back')} className="narrow" glass onClick={() => setSee('left')} />
              )}
              <div className="title">
                <div className="title-line">
                  <h1 title={project.path} id="view-title">
                    {project.name}
                  </h1>
                  <TreeMark project={project} />
                  <SubmoduleMark project={project} status={data} />
                  {standing && <StandingTags standing={standing} />}
                </div>
                <div className="title-line">
                  {data && (
                    <button type="button" className="branch" onClick={() => go('branches')}>
                      <Icon of={GitBranch} />
                      <span>{state.branchName}{data.upstream && ` → ${data.upstream}`}</span>
                    </button>
                  )}
                </div>
                {/* Where there is no room for the words next to the name. */}
                {standing && <StandingWords standing={standing} />}
              </div>
            </>
          }
          center={
            <Views value={tab} options={topOptions} onChange={go} />
          }
          end={
            <>
              <SyncButton state={state} />
              <IconBtn
                glass
                icon={SquareTerminal}
                className="wide"
                label={t(typing ? 'terminal.hide' : 'terminal.open')}
                aria-pressed={typing}
                data-tour="terminal"
                onClick={() => showTerminal(project, !typing)}
              />
              <Btn
                glass
                icon={MessageCircle}
                className="ask"
                data-tour="ask"
                title={t('assistant.short')}
                aria-pressed={asking}
                onClick={() => {
                  setAsking(!asking);
                  setSee('left');
                }}
              >
                {t('assistant.short')}
              </Btn>
            </>
          }
        />
        <div className="body" inert={covered}>
          <FrameProvider value={{ project, asking, showRight: () => setSee('right') }}>
            {!common && (
              <Columns
                left={status.error ? <Problem error={status.error} onRetry={status.reload} /> : <Loading />}
              />
            )}
            {common && tab === 'conflicts' && <ConflictsPane {...common} />}
            {common && tab === 'changes' && (
              <ChangesPane
                {...common}
                banner={common.status.operation ? <Waiting {...common} /> : <FirstCommitHint {...common} />}
              />
            )}
            {common && tab === 'history' && <HistoryPane {...common} />}
            {common && tab === 'branches' && (
              <BranchesPane
                {...common}
                sync={state.sync}
                banner={common.status.operation && <Waiting {...common} />}
                source={source}
                onSource={setSource}
              />
            )}
            {common && tab === 'file' && file && (
              <FileView key={file.path} project={project} path={file.path} heading={file.heading} onClose={onCloseFile} />
            )}
            {common && tab === 'board' && <BoardPane project={home} parts={boardParts} taskList={taskList} onChanged={onChanged} />}
            {common && tab === 'wiki' && <WikiView {...common} onChanged={onChanged} />}
            {common && tab === 'github' && <GitHubView {...common} />}
          </FrameProvider>
        </div>
        <Bar as="nav" height="--tab" className="tabs glass thick" aria-label={t('common.views')} inert={covered}>
          <div className="tab-set" role="tablist" aria-label={t('common.views')} onKeyDown={onTabKeys}>
            {options
              .filter((option) => first.includes(option.id))
              .map((option) => {
                const name = option.id === 'branches' ? t('branch.title') : option.label;
                return (
                  <button
                    key={option.id}
                    type="button"
                    role="tab"
                    aria-selected={option.id === tab}
                    data-tour={`view-${option.id}`}
                    aria-controls="main"
                    // The whole name does not fit under the icon.
                    aria-label={option.id === 'branches' ? option.label : undefined}
                    tabIndex={option.id === tab || (option.id === first[0] && more.includes(tab)) ? 0 : -1}
                    onClick={() => go(option.id)}
                  >
                    <Icon of={ICONS[option.id]} />
                    <span>{name}</span>
                    {option.count ? <span className="tab-count">{` ${option.count}`}</span> : null}
                  </button>
                );
              })}
          </div>
          <MoreViews tabs={more} current={more.includes(tab) ? tab : null} icons={ICONS} other={Ellipsis} onChoose={go} waiting={waiting} />
        </Bar>
      </div>
      <TerminalDock project={project} inert={covered} />
    </div>
  );
}
