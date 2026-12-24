import {
  ArrowDownToLine,
  ArrowUpFromLine,
  FileDiff,
  GitBranch,
  History,
  Menu,
  RefreshCw,
  SquareKanban,
  Sparkles,
  TriangleAlert,
  type LucideIcon,
} from 'lucide-react';
import { useState } from 'react';
import type { Project, Status, Summary } from '../../api/types';
import { useI18n } from '../../i18n';
import { onTabKeys } from '../../lib/tabKeys';
import { useOperation, useProject, type Tab } from '../../logic/project';
import { ProjectLogo } from '../../features/pictures';
import { Assistant } from '../components/Assistant';
import { IntegrateDialog } from '../components/IntegrateDialog';
import { Badge, Button, IconButton, Loading, Problem } from '../components/ui';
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
  board: SquareKanban,
};

interface Props {
  project: Project;
  summary: Summary | undefined;
  onChanged: () => Promise<void>;
  onMenu: () => void;
}

export function ProjectView({ project, summary, onChanged, onMenu }: Props) {
  const { t } = useI18n();
  const [assistant, setAssistant] = useState(false);
  const state = useProject(project, summary, onChanged);
  const { status, data, refresh, tab, tabs, setTab, busy } = state;
  return (
    <div className={`project ${assistant ? 'project--assistant' : ''}`}>
      <div className="project__main">
        <header className="topbar">
          <IconButton icon={Menu} className="only-narrow" label={t('sidebar.open')} onClick={onMenu} />
          <ProjectLogo project={project} size={28} />
          <h1 title={project.path}>{project.name}</h1>
          {data && (
            <button type="button" className="branch-button" onClick={() => setTab('branches')}>
              <GitBranch size={16} aria-hidden />
              <span className="mono">{state.branchName}</span>
              {data.upstream && <span className="muted">→ {data.upstream}</span>}
            </button>
          )}
          <div className="topbar__actions">
            <Button icon={RefreshCw} busy={busy === 'fetch'} title={state.fetchState} onClick={state.fetch}>
              {t('sync.fetch')}
            </Button>
            <Button icon={ArrowDownToLine} busy={busy === 'pull'} disabled={!state.canPull} onClick={state.pull}>
              {`${t('sync.pull')}${data?.behind ? ` ${data.behind}` : ''}`}
            </Button>
            <Button icon={ArrowUpFromLine} busy={busy === 'push'} disabled={!state.canPush} onClick={state.push}>
              {`${t('sync.push')}${data?.ahead ? ` ${data.ahead}` : ''}`}
            </Button>
            <Button icon={Sparkles} aria-pressed={assistant} onClick={() => setAssistant(!assistant)}>
              {t('assistant.short')}
            </Button>
          </div>
        </header>
        {data?.operation && <OperationBar project={project} status={data} refresh={refresh} />}
        {/* Along the top on wide screens, along the bottom on phones. */}
        <div className="tabs tabs--main" role="tablist" aria-label={project.name} onKeyDown={onTabKeys}>
          {tabs.map((name) => {
            const Icon = ICONS[name];
            const count = { conflicts: state.conflicts, changes: state.changed, history: 0, branches: 0, board: 0 }[name];
            return (
              <button
                key={name}
                type="button"
                role="tab"
                id={`tab-${name}`}
                tabIndex={name === tab ? 0 : -1}
                aria-selected={name === tab}
                aria-controls="main-content"
                onClick={() => setTab(name)}
              >
                <Icon size={20} aria-hidden />
                <span>{t(`tab.${name}`)}</span>
                {count > 0 && <Badge tone={name === 'conflicts' ? 'danger' : 'plain'}>{count}</Badge>}
              </button>
            );
          })}
        </div>
        <main id="main-content" role="tabpanel" aria-labelledby={`tab-${tab}`} className="content" tabIndex={-1}>
          {status.error && !data && <Problem error={status.error} onRetry={status.reload} />}
          {status.loading && <Loading />}
          {data && tab === 'conflicts' && <ConflictsView project={project} status={data} refresh={refresh} />}
          {data && tab === 'changes' && <ChangesView project={project} status={data} refresh={refresh} />}
          {data && tab === 'history' && <HistoryView project={project} status={data} />}
          {data && tab === 'branches' && (
            <BranchesView project={project} status={data} refresh={refresh} onIntegrate={state.setSource} />
          )}
          {data && tab === 'board' && <BoardView key={project.id} project={project} />}
        </main>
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
        <Button busy={operation.busy === 'abort'} onClick={operation.abort}>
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
          {t('operation.continue')}
        </Button>
      </div>
    </div>
  );
}
