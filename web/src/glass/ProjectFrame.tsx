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
  TriangleAlert,
  type LucideIcon,
} from 'lucide-react';
import { useEffect, useState, type ReactNode } from 'react';
import type { Project, Summary } from '../api/types';
import { useI18n } from '../i18n';
import { onTabKeys } from '../lib/tabKeys';
import { useAssistant } from '../logic/assistant';
import { FileView } from '../features/files/FileView';
import { GitHubView } from '../features/github/GitHubView';
import { WikiView } from '../features/wiki/WikiView';
import { splitTabs, useProject, type OpenedFile, type Tab } from '../logic/project';
import { Bar } from './Bar';
import { Columns } from './Columns';
import { FrameProvider } from './frame';
import { Btn, Icon, IconBtn, Loading, Problem, Seg } from './kit';
import { BoardPane } from './panes/BoardPane';
import { BranchesPane } from './panes/BranchesPane';
import { ChangesPane } from './panes/ChangesPane';
import { ConflictsPane } from './panes/ConflictsPane';
import { HistoryPane } from './panes/HistoryPane';
import { Waiting } from './panes/Waiting';
import { MoreViews } from '../features/MoreViews';
import { SyncButton, Toolbar } from './Toolbar';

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
  onChanged: () => Promise<void>;
  covered: boolean;
  file: OpenedFile | null;
  onCloseFile: () => void;
  sideToggle: ReactNode;
}

export function ProjectFrame({ project, summary, onChanged, covered, sideToggle, file, onCloseFile }: Props) {
  const { t } = useI18n();
  const state = useProject(project, summary, onChanged, file);
  const assistant = useAssistant(project);
  const [asking, setAsking] = useState(false);
  /** Which side is visible where only one fits. */
  const [see, setSee] = useState<'left' | 'right'>('left');
  const { status, data, refresh, tab, tabs } = state;

  const { source, setTab, setSource } = state;
  // A pull that needs a decision leads to the branch it is about.
  useEffect(() => {
    if (source) setTab('branches');
  }, [source, setTab]);
  // Every view starts with its list, also when conflicts bring theirs to the
  // front. Only a decision starts with what has to be decided.
  useEffect(() => {
    setAsking(false);
    setSee(tab === 'branches' && source ? 'right' : 'left');
    // Choosing another branch in the list must not count as a new view.
  }, [tab]);
  const go = (next: Tab) => {
    if (next !== 'branches') setSource(null);
    setTab(next);
    setAsking(false);
    setSee('left');
  };
  const options = tabs.map((name) => ({ id: name, label: t(`tab.${name}`), count: state.count(name) }));
  const { first, more } = splitTabs(tabs);
  const common = data && { project, status: data, refresh };

  return (
    <div className="work" data-see={see}>
      <Toolbar
        inert={covered}
        start={
          <>
            {sideToggle}
            {see === 'right' && (
              <IconBtn icon={ChevronLeft} label={t('common.back')} className="narrow" glass onClick={() => setSee('left')} />
            )}
            <div className="title">
              <h1 title={project.path} id="view-title">
                {project.name}
              </h1>
              {data && (
                <button type="button" className="branch" onClick={() => go('branches')}>
                  <Icon of={GitBranch} />
                  <span>{state.branchName}</span>
                </button>
              )}
            </div>
          </>
        }
        center={
          <Seg
            glass
            tabs="main"
            className="views"
            label={t('common.views')}
            value={tab}
            options={options}
            onChange={go}
          />
        }
        end={
          <>
            <SyncButton state={state} />
            <Btn
              glass
              icon={MessageCircle}
              className="ask"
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
        <FrameProvider value={{ assistant, asking, showRight: () => setSee('right') }}>
          {!common && (
            <Columns
              left={status.error ? <Problem error={status.error} onRetry={status.reload} /> : <Loading />}
            />
          )}
          {common && tab === 'conflicts' && <ConflictsPane {...common} />}
          {common && tab === 'changes' && (
            <ChangesPane {...common} banner={common.status.operation && <Waiting {...common} />} />
          )}
          {common && tab === 'history' && <HistoryPane {...common} />}
          {common && tab === 'branches' && (
            <BranchesPane
              {...common}
              banner={common.status.operation && <Waiting {...common} />}
              source={source}
              onSource={setSource}
            />
          )}
          {common && tab === 'file' && file && (
            <FileView key={file.path} project={project} path={file.path} refresh={refresh} onClose={onCloseFile} />
          )}
          {common && tab === 'board' && <BoardPane project={project} />}
          {common && tab === 'wiki' && <WikiView {...common} onChanged={onChanged} />}
          {common && tab === 'github' && <GitHubView {...common} />}
        </FrameProvider>
      </div>
      <Bar as="nav" height="--tab" className="tabs glass thick" aria-label={t('common.views')} inert={covered}>
        <div className="tab-set" role="tablist" aria-label={t('common.views')} onKeyDown={onTabKeys}>
          {options
            .filter((option) => first.includes(option.id))
            .map((option) => (
              <button
                key={option.id}
                type="button"
                role="tab"
                aria-selected={option.id === tab}
                aria-controls="main"
                tabIndex={option.id === tab || (option.id === first[0] && more.includes(tab)) ? 0 : -1}
                onClick={() => go(option.id)}
              >
                <Icon of={ICONS[option.id]} />
                <span>
                  {option.label}
                  {option.count ? ` ${option.count}` : ''}
                </span>
              </button>
            ))}
        </div>
        <MoreViews tabs={more} current={more.includes(tab) ? tab : null} icons={ICONS} other={Ellipsis} onChoose={go} />
      </Bar>
    </div>
  );
}
