import { FileClock } from 'lucide-react';
import { useMemo, useRef, useState } from 'react';
import { api } from '../../api/client';
import type { Blame, CommitDetail, CommitPage, FileDiff, Project } from '../../api/types';
import { useI18n } from '../../i18n';
import { useResource } from '../../lib/useResource';
import { useFindable } from '../../logic/find';
import { useKit } from '../../parts/kit';
import { Pieces, PlainNote, useCodeLines } from '../code';
import { FindBar, FindLoading } from '../find/FindBar';
import { Difference } from '../submodules/StepView';

interface Props {
  project: Project;
  path: string;
  commit?: string;
  view: 'history' | 'lines';
}

/** The past of one file: all its commits, or the origin of every line. */
export function FileStory({ project, path, commit, view: start }: Props) {
  const { t } = useI18n();
  const { Views, names } = useKit();
  const [view, setView] = useState<string>(start);
  return (
    <>
      <p className={`${names.mono} break-anywhere`}>{path}</p>
      <Views
        label={t('file.views')}
        value={view}
        options={[
          { id: 'history', label: t('file.history') },
          { id: 'lines', label: t('file.lines') },
        ]}
        onChange={setView}
      />
      <FindBar slot="file-story" sticky />
      {view === 'history' ? (
        <Past project={project} path={path} />
      ) : (
        <Lines project={project} path={path} commit={commit} />
      )}
    </>
  );
}

function Past({ project, path }: { project: Project; path: string }) {
  const { t, ago, dateTime } = useI18n();
  const { Empty, Problem, names } = useKit();
  const [chosen, setChosen] = useState<string | null>(null);
  const page = useResource(`${project.id}:${path}`, () => api.get<CommitPage>(`/projects/${project.id}/commits`, { path, limit: 200 }));
  const commits = page.data?.commits;
  const current = commits?.find((commit) => commit.id === chosen) ?? commits?.[0];
  const area = useRef<HTMLDivElement>(null);
  const waiting = useFindable(area, {
    slot: 'file-story',
    fileKey: `${current?.id ?? ''}:${path}`,
    requestKey: `${project.id}:${path}:${chosen ?? ''}`,
  });
  const diff = useResource(current ? `${project.id}:${current.id}:${path}` : null, async () => {
    // The file can have had another name in this commit.
    const base = `/projects/${project.id}/commits/${current!.id}`;
    const detail = await api.get<CommitDetail>(base);
    const file = detail.files.find((item) => item.path === path);
    return api.get<FileDiff>(`${base}/diff`, { path, old_path: file?.old_path });
  });
  if (page.error) return <Problem error={page.error} onRetry={page.reload} />;
  if (!commits) return <FindLoading target={waiting} />;
  if (!current) return <Empty icon={FileClock} title={t('file.no_history')} />;
  return (
    <>
      <ul className="plain-list plain-list--pick" aria-label={t('file.history')}>
        {commits.map((commit) => (
          <li key={commit.id}>
            <button type="button" aria-current={commit === current || undefined} onClick={() => setChosen(commit.id)}>
              <span className="plain-list__text">{commit.subject}</span>
              <span className={names.muted}>
                {commit.author} · <time title={dateTime(commit.date)}>{ago(commit.date)}</time> ·{' '}
                <span className={names.mono}>{commit.id.slice(0, 8)}</span>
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
                <span className="origins-table__subject">{block.commit ? block.subject : t('file.not_committed')}</span>
                {block.commit && (
                  <span className={names.muted}>
                    {block.author} · {ago(block.date)}
                  </span>
                )}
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
