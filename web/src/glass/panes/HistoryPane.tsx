import { GitCommitHorizontal, Search } from 'lucide-react';
import type { Commit, Project } from '../../api/types';
import { useI18n } from '../../i18n';
import type { GraphRow } from '../../lib/graph';
import { useCommitDetail, useHistory } from '../../logic/history';
import { useSignatures, type Checked } from '../../logic/signatures';
import { Graph } from '../../parts/Graph';
import { FileContent } from '../../features/preview/FileContent';
import { SignatureLine, SignatureMark } from '../../features/SignatureMark';
import { Columns } from '../Columns';
import { useFrame } from '../frame';
import { Btn, Empty, Icon, Loading, Problem } from '../kit';
import { Diff, Files, type PaneProps } from './shared';

export function HistoryPane({ project, status }: PaneProps) {
  const { t } = useI18n();
  const { showRight } = useFrame();
  const history = useHistory(project, status);
  const { first, commits, graph, current } = history;
  const signatures = useSignatures(
    project,
    commits.map((commit) => commit.id),
  );
  return (
    <Columns
      left={
        <>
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
                checked={signatures.get(commit.id)}
                row={graph?.[index]}
                current={commit.id === current}
                onSelect={() => {
                  history.select(commit.id);
                  showRight();
                }}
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
      right={current ? <CommitDetails key={current} project={project} id={current} checked={signatures.get(current)} /> : <span />}
    />
  );
}

/** More labels than this push the message out of sight. */
const MAX_REFS = 2;

interface RowProps {
  commit: Commit;
  checked: Checked | undefined;
  row?: GraphRow;
  current: boolean;
  onSelect: () => void;
}

function CommitRow({ commit, checked, row, current, onSelect }: RowProps) {
  const { ago, dateTime } = useI18n();
  const { refs } = commit;
  return (
    <li>
      <button type="button" className="pickrow" aria-current={current || undefined} onClick={onSelect}>
        {row && <Graph row={row} />}
        <span className="two">
          <span className="top-line">
            {refs.slice(0, MAX_REFS).map((name) => (
              <span key={name} className={`tag ${name.startsWith('HEAD') ? 'ok' : ''}`}>
                {name.replace('HEAD -> ', '').replace('tag: ', '')}
              </span>
            ))}
            {refs.length > MAX_REFS && (
              <span className="small muted" title={refs.slice(MAX_REFS).join(', ')}>
                +{refs.length - MAX_REFS}
              </span>
            )}
            <SignatureMark checked={checked} quiet />
            <span className="name">{commit.subject}</span>
          </span>
          <span className="small muted">
            {commit.author} ·{' '}
            <time dateTime={commit.date} title={dateTime(commit.date)}>
              {ago(commit.date)}
            </time>
          </span>
        </span>
      </button>
    </li>
  );
}

function CommitDetails({ project, id, checked }: { project: Project; id: string; checked: Checked | undefined }) {
  const { t, dateTime } = useI18n();
  const { detail, file, changed, setPath, diff, subject, body } = useCommitDetail(project, id);
  if (detail.error) return <Problem error={detail.error} onRetry={detail.reload} />;
  if (!detail.data) return <Loading />;
  return (
    <>
      <div className="stack">
        <h2>{subject}</h2>
        {body && <p className="prose">{body}</p>}
        <p className="small muted prose">
          {detail.data.author} &lt;{detail.data.email}&gt; · {dateTime(detail.data.date)}
          {'\n'}
          <span className="mono">{id}</span>
        </p>
        <SignatureLine checked={checked} />
      </div>
      {detail.data.files.length === 0 ? (
        <p className="missing">{t('history.no_files')}</p>
      ) : (
        <div className="card">
          <Files
            label={t('history.files')}
            files={detail.data.files}
            selected={file?.path ?? null}
            onSelect={(item) => setPath(item.path)}
          />
        </div>
      )}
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
