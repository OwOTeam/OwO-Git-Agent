import { GitCommitHorizontal, ListOrdered, Search } from 'lucide-react';
import { useEffect, useRef, type MouseEvent } from 'react';
import type { Commit, Label, Project, Status } from '../../api/types';
import { useI18n } from '../../i18n';
import type { GraphRow } from '../../lib/graph';
import { ComparisonStart, useCommitDetail, useComparisonStart, useHistory } from '../../logic/history';
import { useFindable } from '../../logic/find';
import { useHistoryParts, type HistoryParts } from '../../logic/historyParts';
import { useMenu } from '../../logic/menu';
import { useCommitMenu, useFileMenu } from '../../logic/menus';
import { useSignatures, type Checked } from '../../logic/signatures';
import { useTools } from '../../logic/tools';
import { Graph } from '../../parts/Graph';
import { Labels, readLabels } from '../../parts/Labels';
import { CommitFacts } from '../../features/commit/CommitFacts';
import { ChangedFiles } from '../../features/files/ChangedFiles';
import { FindBar, FindButton, FindLoading } from '../../features/find/FindBar';
import { HistorySwitch } from '../../features/history/HistorySwitch';
import { FileContent } from '../../features/preview/FileContent';
import { SignatureMark } from '../../features/SignatureMark';
import { Columns } from '../Columns';
import { useFrame } from '../frame';
import { People } from '../../features/people/People';
import { Btn, Empty, Icon, IconBtn, Loading, Problem } from '../kit';
import { Diff, type PaneProps } from './shared';

export function HistoryPane(props: PaneProps) {
  const parts = useHistoryParts(props.project, props.status);
  const start = useComparisonStart(props.project);
  if (parts.part === 'commits') return (
    <ComparisonStart value={start}>
      <Commits {...props} parts={parts} />
    </ComparisonStart>
  );
  return (
    <Columns
      left={
        <>
          <HistorySwitch parts={parts} />
          <People project={props.project} found={parts.people} status={props.status} />
        </>
      }
    />
  );
}

function Commits({ project, status, parts }: PaneProps & { parts: HistoryParts }) {
  const { t } = useI18n();
  const { showRight } = useFrame();
  const history = useHistory(project, status, parts);
  const { first, commits, graph, current, led } = history;
  const show = useRef(showRight);
  show.current = showRight;
  useEffect(() => {
    if (!led) return;
    // A view that opens begins on the left. This comes after it.
    const frame = requestAnimationFrame(() => show.current());
    return () => cancelAnimationFrame(frame);
  }, [led]);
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
          <HistorySwitch parts={parts} />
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
            <Btn kind="quiet" busy={history.busy === 'more'} onClick={history.loadMore}>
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
            <span className="mono no-break">{commit.id.slice(0, 8)}</span>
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
  const diffArea = useRef<HTMLDivElement>(null);
  const waiting = useFindable(diffArea, {
    slot: 'history',
    fileKey: `${id}:${changed?.path ?? ''}`,
    requestKey: `${project.id}:${id}`,
  });
  if (detail.error) return <Problem error={detail.error} onRetry={detail.reload} />;
  if (!detail.data) return <FindLoading target={waiting} />;
  const { files } = detail.data;
  const title = (
    <>
      {t('history.files')} <span className="muted">{files.length}</span>
    </>
  );
  return (
    <>
      <CommitFacts {...{ project, status, subject, body, checked }} detail={detail.data} onSelect={onFollow} />
      <section className="card">
        {files.length === 0 ? (
          <>
            <h2>{title}</h2>
            <p className="missing">{t('history.no_files')}</p>
          </>
        ) : (
          <ChangedFiles
            key={id}
            title={title}
            files={files}
            selected={file?.path ?? null}
            onSelect={(item) => setPath(item.path)}
            menu={menu.entries}
          />
        )}
      </section>
      {diff.error && <Problem error={diff.error} onRetry={diff.reload} />}
      {diff.loading && file && <FindLoading target={waiting} />}
      {diff.data && changed && (
        <>
          <div className="diff-head">
            <h3 className="mono" data-copyable>
              {changed.path}
            </h3>
            <FindButton slot="history" />
          </div>
          <FindBar slot="history" sticky />
          <div className="find-scope" ref={diffArea}>
            <FileContent project={project} file={changed} diff={diff.data}>
              <Diff diff={diff.data} />
            </FileContent>
          </div>
        </>
      )}
    </>
  );
}
