import { FileClock } from 'lucide-react';
import { useLayoutEffect, useMemo, useRef } from 'react';
import { api } from '../../api/client';
import type { Blame, CommitDetail, FileDiff, Project } from '../../api/types';
import { useI18n } from '../../i18n';
import { useResource } from '../../lib/useResource';
import { useFindable } from '../../logic/find';
import { useFileHistory } from '../../logic/history';
import { useKit } from '../../parts/kit';
import { Pieces, PlainNote, useCodeLines } from '../code';
import { FindBar, FindLoading } from '../find/FindBar';
import { Difference } from '../submodules/StepView';

interface Props {
  project: Project;
  path: string;
  commit?: string;
  view: 'history' | 'lines';
  onClose: () => void;
}

/** The past of one file: all its commits, or the origin of every line. */
export function FileStory({ project, path, commit, view: start, onClose }: Props) {
  const { t } = useI18n();
  const { Views, Window, names } = useKit();
  const history = useFileHistory(project, path, commit, start);
  const { view, current } = history;
  const name = path.split('/').at(-1)!;
  const revision = current?.slice(0, 8) ?? (view === 'lines' ? t('storage.way') : null);
  return (
    <Window title={revision ? `${name} @ ${revision}` : name} wide onClose={onClose}>
      <p className={`${names.mono} break-anywhere`}>{path}</p>
      <Views
        label={t('file.views')}
        value={view}
        options={[
          { id: 'history', label: t('file.history') },
          { id: 'lines', label: t('file.lines') },
        ]}
        onChange={history.setView}
      />
      <FindBar slot="file-story" sticky />
      {view === 'history' ? (
        <Past project={project} path={path} history={history} />
      ) : (
        <Lines project={project} path={path} commit={current} />
      )}
    </Window>
  );
}

function Past({ project, path, history }: { project: Project; path: string; history: ReturnType<typeof useFileHistory> }) {
  const { t, ago, dateTime } = useI18n();
  const { Empty, Problem, names } = useKit();
  const { current, page, chosen, select } = history;
  const commits = page.data;
  const selected = useRef<HTMLButtonElement>(null);
  useLayoutEffect(() => {
    selected.current?.scrollIntoView({ block: 'nearest' });
  }, [commits, current]);
  const area = useRef<HTMLDivElement>(null);
  const waiting = useFindable(area, {
    slot: 'file-story',
    fileKey: `${current ?? ''}:${path}`,
    requestKey: `${project.id}:${path}:${chosen ?? ''}`,
  });
  const diff = useResource(current && commits ? `${project.id}:${current}:${path}` : null, async () => {
    // The file can have had another name in this commit.
    const base = `/projects/${project.id}/commits/${current}`;
    const detail = await api.get<CommitDetail>(base);
    const file = detail.files.find((item) => item.path === path);
    return api.get<FileDiff>(`${base}/diff`, { path, old_path: file?.old_path });
  });
  if (page.error) return <Problem error={page.error} onRetry={page.reload} />;
  if (!commits) return <FindLoading target={waiting} />;
  if (!current) return <Empty icon={FileClock} title={t('file.no_history')} />;
  return (
    <>
      <ul className="plain-list plain-list--pick file-revisions" aria-label={t('file.history')}>
        {commits.map((commit) => (
          <li key={commit.id}>
            <button
              type="button"
              ref={commit.id === current ? selected : undefined}
              aria-current={commit.id === current || undefined}
              onClick={() => select(commit.id)}
            >
              <span className="plain-list__text">{commit.subject}</span>
              <span className={names.muted}>
                {commit.author} · <time title={dateTime(commit.date)}>{ago(commit.date)}</time> ·{' '}
                <span className={`${names.mono} no-break`}>{commit.id.slice(0, 8)}</span>
              </span>
            </button>
          </li>
        ))}
      </ul>
      {diff.error ? (
        <Problem error={diff.error} onRetry={diff.reload} />
      ) : diff.data ? (
        <div className="find-scope" ref={area}>
          <Difference project={project} diff={diff.data} />
        </div>
      ) : (
        <FindLoading target={waiting} />
      )}
    </>
  );
}

function Lines({ project, path, commit }: { project: Project; path: string; commit?: string }) {
  const { t, ago, dateTime } = useI18n();
  const { Problem, names } = useKit();
  const area = useRef<HTMLDivElement>(null);
  const waiting = useFindable(area, { slot: 'file-story', fileKey: `blame:${project.id}:${path}:${commit ?? ''}` });
  const found = useResource(`${path}:${commit}`, () =>
    api.get<Blame>(`/projects/${project.id}/blame`, { path, commit }),
  );
  const text = useMemo(() => found.data?.blocks.flatMap((block) => block.lines).join('\n') ?? '', [found.data]);
  const { lines, plain } = useCodeLines(text, path);
  if (found.error) return <Problem error={found.error} onRetry={found.reload} />;
  if (!found.data) return <FindLoading target={waiting} />;
  const start = found.data.blocks[0]?.first ?? 1;
  return (
    <div className="origins-table" ref={area} role="region" aria-label={t('file.lines')} tabIndex={0}>
      {plain && <PlainNote />}
      <table>
        <tbody>
          {found.data.blocks.map((block) => (
            <tr key={block.first}>
              <th scope="row" title={block.commit ? `${dateTime(block.date)}\n${block.commit}` : undefined}>
                <div className="origins-table__group">
                  <span className="origins-table__subject">{block.commit ? block.subject : t('file.not_committed')}</span>
                  {block.commit && (
                    <span className={names.muted}>
                      {block.author} · <span className={`${names.mono} no-break`}>{block.commit.slice(0, 8)}</span> · {ago(block.date)}
                    </span>
                  )}
                </div>
              </th>
              <td className="origins-table__numbers">
                {block.lines.map((_, at) => (
                  <span key={at}>{block.first + at}</span>
                ))}
              </td>
              <td>
                <pre>
                  {block.lines.map((line, at) => (
                    <span key={at}>
                      {at > 0 && '\n'}
                      {lines ? <Pieces pieces={lines[block.first - start + at] ?? []} /> : line}
                    </span>
                  ))}
                </pre>
              </td>
            </tr>
          ))}
        </tbody>
      </table>
      {found.data.cut && <p className={names.muted}>{t('file.cut')}</p>}
    </div>
  );
}
