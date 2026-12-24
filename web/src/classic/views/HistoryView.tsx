import { GitCommitHorizontal, Search } from 'lucide-react';
import type { Commit, Project, Status } from '../../api/types';
import { useI18n } from '../../i18n';
import type { GraphRow } from '../../lib/graph';
import { useCommitDetail, useHistory } from '../../logic/history';
import { useSignatures, type Checked } from '../../logic/signatures';
import { Graph } from '../../parts/Graph';
import { FileContent } from '../../features/preview/FileContent';
import { SignatureLine, SignatureMark } from '../../features/SignatureMark';
import { DiffView } from '../components/DiffView';
import { FileList } from '../components/FileList';
import { Badge, Button, Empty, Loading, Problem } from '../components/ui';

export function HistoryView({ project, status }: { project: Project; status: Status }) {
  const { t } = useI18n();
  const history = useHistory(project, status);
  const { first, commits, graph, current } = history;
  const signatures = useSignatures(
    project,
    commits.map((commit) => commit.id),
  );
  return (
    <div className="split split--history">
      <div className="split__list">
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
              checked={signatures.get(commit.id)}
              row={graph?.[index]}
              current={commit.id === current}
              onSelect={() => history.select(commit.id)}
            />
          ))}
        </ol>
        {history.hasMore && (
          <Button busy={history.busy === 'more'} onClick={history.loadMore}>
            {t('history.more')}
          </Button>
        )}
      </div>
      <div className="split__detail">{current && <CommitView key={current} project={project} id={current} checked={signatures.get(current)} />}</div>
    </div>
  );
}

interface RowProps {
  commit: Commit;
  checked: Checked | undefined;
  row?: GraphRow;
  current: boolean;
  onSelect: () => void;
}

function CommitRow({ commit, checked, row, current, onSelect }: RowProps) {
  const { ago, dateTime } = useI18n();
  return (
    <li className={current ? 'commits__current' : ''}>
      <button type="button" aria-current={current || undefined} onClick={onSelect}>
        {row && <Graph row={row} />}
        <span className="commits__text">
          <span className="commits__subject">
            {commit.refs.map((name) => (
              <Badge
                key={name}
                tone={name.startsWith('HEAD') ? 'primary' : name.startsWith('tag: ') ? 'warning' : 'plain'}
              >
                {name.replace('HEAD -> ', '').replace('tag: ', '')}
              </Badge>
            ))}
            <SignatureMark checked={checked} quiet />
            {commit.subject}
          </span>
          <span className="commits__meta">
            {commit.author} ·{' '}
            <time dateTime={commit.date} title={dateTime(commit.date)}>
              {ago(commit.date)}
            </time>{' '}
            · <span className="mono">{commit.id.slice(0, 8)}</span>
          </span>
        </span>
      </button>
    </li>
  );
}

function CommitView({ project, id, checked }: { project: Project; id: string; checked: Checked | undefined }) {
  const { t, dateTime } = useI18n();
  const { detail, file, changed, setPath, diff, subject, body } = useCommitDetail(project, id);
  if (detail.error) return <Problem error={detail.error} onRetry={detail.reload} />;
  if (!detail.data) return <Loading />;
  return (
    <article className="commit">
      <header>
        <h2>{subject}</h2>
        {body && <pre className="commit__body">{body}</pre>}
        <p className="muted">
          {detail.data.author} &lt;{detail.data.email}&gt; · {dateTime(detail.data.date)}
        </p>
        <p className="mono muted">{id}</p>
        <SignatureLine checked={checked} />
      </header>
      {detail.data.files.length === 0 ? (
        <p className="hint commit__empty">{t('history.no_files')}</p>
      ) : (
        <FileList
          label={t('history.files')}
          files={detail.data.files}
          selected={file?.path ?? null}
          onSelect={(item) => setPath(item.path)}
        />
      )}
      {diff.error && <Problem error={diff.error} onRetry={diff.reload} />}
      {diff.loading && file && <Loading />}
      {diff.data && changed && (
        <FileContent project={project} file={changed}>
          <DiffView diff={diff.data} />
        </FileContent>
      )}
    </article>
  );
}
