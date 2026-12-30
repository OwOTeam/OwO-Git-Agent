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
import { People } from '../../features/people/People';
import { DiffView } from '../components/DiffView';
import { Button, Empty, IconButton, Loading, Problem } from '../components/ui';

interface Props {
  project: Project;
  status: Status;
}

export function HistoryView(props: Props) {
  const parts = useHistoryParts(props.project, props.status);
  const start = useComparisonStart(props.project);
  if (parts.part === 'commits') return (
    <ComparisonStart value={start}>
      <Commits {...props} parts={parts} />
    </ComparisonStart>
  );
  return (
    <div className="page">
      <HistorySwitch parts={parts} />
      <People project={props.project} found={parts.people} status={props.status} />
    </div>
  );
}

function Commits({ project, status, parts }: Props & { parts: HistoryParts }) {
  const { t } = useI18n();
  const history = useHistory(project, status, parts);
  const { first, commits, graph, current, led } = history;
  const detail = useRef<HTMLDivElement>(null);
  const isListed = commits.length > 0;
  useEffect(() => {
    // In a narrow window the details are below the list, which takes its place first.
    if (led && isListed && matchMedia('(max-width: 760px)').matches) detail.current?.scrollIntoView();
  }, [led, isListed]);
  const menu = useMenu();
  const commitMenu = useCommitMenu(project, status);
  const tools = useTools();
  const signatures = useSignatures(
    project,
    commits.map((commit) => commit.id),
  );
  return (
    <div className="split split--history">
      <div className="split__list">
        <HistorySwitch parts={parts} />
        <div className="toolbar">
          <div className="search">
            <Search size={16} aria-hidden />
            <input
              type="search"
              value={history.typed}
              placeholder={t('history.search')}
              aria-label={t('history.search')}
              onChange={(event) => history.setTyped(event.target.value)}
            />
          </div>
          <label className="check">
            <input type="checkbox" checked={history.all} onChange={(event) => history.setAll(event.target.checked)} />
            {t('history.all')}
          </label>
          <IconButton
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
        <ol className="commits" aria-label={t('tab.history')} hidden={!commits.length}>
          {commits.map((commit, index) => (
            <CommitRow
              key={commit.id}
              commit={commit}
              labels={readLabels(commit.refs, history.remotes)}
              checked={signatures.get(commit.id)}
              row={graph?.[index]}
              current={commit.id === current}
              onSelect={() => history.select(commit.id)}
              onMenu={(event) => menu.open(event, commit.subject, commitMenu.entries(commit))}
            />
          ))}
        </ol>
        {history.hasMore && (
          <Button tone="quiet" busy={history.busy === 'more'} onClick={history.loadMore}>
            {t('history.more')}
          </Button>
        )}
      </div>
      <div className="split__detail" ref={detail}>
        {current && (
          <CommitView
            key={current}
            {...{ project, status }}
            id={current}
            checked={signatures.get(current)}
            onFollow={history.follow}
          />
        )}
      </div>
    </div>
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
    <li className={current ? 'commits__current' : ''} onContextMenu={onMenu}>
      <button type="button" aria-current={current || undefined} onClick={onSelect}>
        {row && <Graph row={row} />}
        <span className="commits__text">
          <span className="commits__subject">{commit.subject}</span>
          <span className="commits__meta">
            <span>
              {commit.author} ·{' '}
              <time dateTime={commit.date} title={dateTime(commit.date)}>
                {ago(commit.date)}
              </time>{' '}
              · <span className="mono no-break">{commit.id.slice(0, 8)}</span>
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

function CommitView({ project, status, id, checked, onFollow }: DetailProps) {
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
    <article className="commit">
      <CommitFacts {...{ project, status, subject, body, checked }} detail={detail.data} onSelect={onFollow} />
      <section className="panel">
        {files.length === 0 ? (
          <>
            <h2>{title}</h2>
            <p className="hint">{t('history.no_files')}</p>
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
        <div className="commit__diff find-scope">
          <div className="diff-head">
            <h3 className="mono" data-copyable>
              {changed.path}
            </h3>
            <FindButton slot="history" />
          </div>
          <FindBar slot="history" sticky />
          <div className="find-scope" ref={diffArea}>
            <FileContent project={project} file={changed} diff={diff.data}>
              <DiffView diff={diff.data} />
            </FileContent>
          </div>
        </div>
      )}
    </article>
  );
}
