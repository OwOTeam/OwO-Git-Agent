import { GitCommitHorizontal, ListOrdered, Search } from 'lucide-react';
import { useState, type MouseEvent, type ReactNode } from 'react';
import type { Commit, Label, Project, Status } from '../../api/types';
import { useI18n } from '../../i18n';
import type { GraphRow } from '../../lib/graph';
import { useCommitDetail, useHistory } from '../../logic/history';
import { useMenu } from '../../logic/menu';
import { useCommitMenu, useFileMenu } from '../../logic/menus';
import { useSignatures, type Checked } from '../../logic/signatures';
import { useTools } from '../../logic/tools';
import { Graph } from '../../parts/Graph';
import { Labels, readLabels } from '../../parts/Labels';
import { CommitFacts } from '../../features/commit/CommitFacts';
import { FileContent } from '../../features/preview/FileContent';
import { SignatureMark } from '../../features/SignatureMark';
import { Columns } from '../Columns';
import { useFrame } from '../frame';
import { People } from '../../features/people/People';
import { Btn, Empty, Icon, IconBtn, Loading, Problem, Seg } from '../kit';
import { Diff, Files, type PaneProps } from './shared';

type Part = 'commits' | 'people';

export function HistoryPane(props: PaneProps) {
  const { t } = useI18n();
  const [part, setPart] = useState<Part>('commits');
  const head = (
    <Seg<Part>
      label={t('tab.history')}
      value={part}
      options={[
        { id: 'commits', label: t('history.commits') },
        { id: 'people', label: t('people.title') },
      ]}
      onChange={setPart}
    />
  );
  if (part === 'commits') return <Commits {...props} head={head} />;
  return (
    <Columns
      left={
        <>
          {head}
          <People {...props} />
        </>
      }
    />
  );
}

function Commits({ project, status, head }: PaneProps & { head: ReactNode }) {
  const { t } = useI18n();
  const { showRight } = useFrame();
  const history = useHistory(project, status);
  const { first, commits, graph, current } = history;
  const menu = useMenu();
  const commitMenu = useCommitMenu(project, status);
  const tools = useTools();
  const signatures = useSignatures(
    project,
    commits.map((commit) => commit.id),
  );
  return (
    <Columns
      left={
        <>
          {head}
          <div className="row">
            <div className="find grow">
              <Icon of={Search} />
              <input
                type="search"
                value={history.typed}
                placeholder={t('history.search')}
                aria-label={t('history.search')}
                onChange={(event) => history.setTyped(event.target.value)}
              />
            </div>
            <label className="pick">
              <input type="checkbox" checked={history.all} onChange={(event) => history.setAll(event.target.checked)} />
              {t('history.all')}
            </label>
            <IconBtn
              icon={ListOrdered}
              label={t('git.tidy')}
              disabled={Boolean(status.operation)}
              onClick={() => tools.open({ kind: 'tidy', project })}
            />
          </div>
          {first.error && <Problem error={first.error} onRetry={first.reload} />}
          {first.loading && <Loading />}
          {first.data && commits.length === 0 && (
            <Empty icon={GitCommitHorizontal} title={t(history.searching ? 'history.no_hits' : 'history.empty')} />
          )}
          <ol className="rows commit-row" aria-label={t('tab.history')} hidden={!commits.length}>
            {commits.map((commit, index) => (
              <CommitRow
                key={commit.id}
                commit={commit}
                labels={readLabels(commit.refs, history.remotes)}
                checked={signatures.get(commit.id)}
                row={graph?.[index]}
                current={commit.id === current}
                onSelect={() => {
                  history.select(commit.id);
                  showRight();
                }}
                onMenu={(event) => menu.open(event, commit.subject, commitMenu.entries(commit))}
              />
            ))}
          </ol>
          {history.hasMore && (
            <Btn busy={history.busy === 'more'} onClick={history.loadMore}>
              {t('history.more')}
            </Btn>
          )}
        </>
      }
      rightKey={current}
      rightLabel={t('git.commit')}
      right={
        current ? (
          <CommitDetails
            key={current}
            {...{ project, status }}
            id={current}
            checked={signatures.get(current)}
            onFollow={history.follow}
          />
        ) : (
          <span />
        )
      }
    />
  );
}

/** More names than this say little, and the detail lists them all. */
const MOST_LABELS = 3;

interface RowProps {
  commit: Commit;
  labels: Label[];
  checked: Checked | undefined;
  row?: GraphRow;
  current: boolean;
  onSelect: () => void;
  onMenu: (event: MouseEvent) => void;
}

function CommitRow({ commit, labels, checked, row, current, onSelect, onMenu }: RowProps) {
  const { ago, dateTime } = useI18n();
  return (
    <li onContextMenu={onMenu}>
      <button type="button" className="pickrow" aria-current={current || undefined} onClick={onSelect}>
        {row && <Graph row={row} />}
        <span className="two">
          <span className="name">{commit.subject}</span>
          <span className="top-line small muted">
            <span className="cut">
              {commit.author} ·{' '}
              <time dateTime={commit.date} title={dateTime(commit.date)}>
                {ago(commit.date)}
              </time>
            </span>
            <SignatureMark checked={checked} quiet />
          </span>
          {labels.length > 0 && <Labels labels={labels} most={MOST_LABELS} />}
        </span>
      </button>
    </li>
  );
}

interface DetailProps {
  project: Project;
  status: Status;
  id: string;
  checked: Checked | undefined;
  onFollow: (id: string) => void;
}

function CommitDetails({ project, status, id, checked, onFollow }: DetailProps) {
  const { t } = useI18n();
  const { detail, file, changed, setPath, diff, subject, body } = useCommitDetail(project, id);
  const menu = useFileMenu({ project, commit: id });
  if (detail.error) return <Problem error={detail.error} onRetry={detail.reload} />;
  if (!detail.data) return <Loading />;
  const { files } = detail.data;
  return (
    <>
      <CommitFacts {...{ project, status, subject, body, checked }} detail={detail.data} onSelect={onFollow} />
      <section className="card">
        <h2>
          {t('history.files')} <span className="muted">{files.length}</span>
        </h2>
        {files.length === 0 ? (
          <p className="missing">{t('history.no_files')}</p>
        ) : (
          <Files
            label={t('history.files')}
            files={files}
            selected={file?.path ?? null}
            onSelect={(item) => setPath(item.path)}
            menu={menu.entries}
          />
        )}
      </section>
      {diff.error && <Problem error={diff.error} onRetry={diff.reload} />}
      {diff.loading && file && <Loading />}
      {diff.data && changed && (
        <FileContent project={project} file={changed}>
          <Diff diff={diff.data} />
        </FileContent>
      )}
    </>
  );
}
