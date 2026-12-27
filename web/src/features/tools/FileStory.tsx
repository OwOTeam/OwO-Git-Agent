import { FileClock } from 'lucide-react';
import { useMemo, useRef, useState } from 'react';
import { api } from '../../api/client';
import type { Blame, CommitDetail, CommitPage, FileDiff, Project } from '../../api/types';
import { useI18n } from '../../i18n';
import { useResource } from '../../lib/useResource';
import { useFindable } from '../../logic/find';
import { useKit } from '../../parts/kit';
import { Pieces, PlainNote, useCodeLines } from '../code';
import { FindBar } from '../find/FindBar';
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
  const { Empty, Loading, Problem, names } = useKit();
  const [chosen, setChosen] = useState<string | null>(null);
  const page = useResource(path, () => api.get<CommitPage>(`/projects/${project.id}/commits`, { path, limit: 200 }));
  if (page.error) return <Problem error={page.error} onRetry={page.reload} />;
  if (!page.data) return <Loading />;
  const { commits } = page.data;
  if (!commits.length) return <Empty icon={FileClock} title={t('file.no_history')} />;
  const current = commits.find((commit) => commit.id === chosen) ?? commits[0]!;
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
      <Change key={current.id} project={project} commit={current.id} path={path} />
    </>
  );
}

function Change({ project, commit, path }: { project: Project; commit: string; path: string }) {
  const { Loading, Problem } = useKit();
  const area = useRef<HTMLDivElement>(null);
  useFindable(area, { slot: 'file-story', fileKey: `${commit}:${path}` });
  const base = `/projects/${project.id}/commits/${commit}`;
  const diff = useResource(commit, async () => {
    // The file can have had another name in this commit.
    const detail = await api.get<CommitDetail>(base);
    const file = detail.files.find((item) => item.path === path);
    return api.get<FileDiff>(`${base}/diff`, { path, old_path: file?.old_path });
  });
  if (diff.error) return <Problem error={diff.error} onRetry={diff.reload} />;
  return diff.data ? (
    <div className="find-scope" ref={area}>
      <Difference project={project} diff={diff.data} />
    </div>
  ) : (
    <Loading />
  );
}

function Lines({ project, path, commit }: { project: Project; path: string; commit?: string }) {
  const { t, ago, dateTime } = useI18n();
  const { Loading, Problem, names } = useKit();
  const area = useRef<HTMLDivElement>(null);
  useFindable(area, { slot: 'file-story', fileKey: `blame:${path}:${commit ?? ''}` });
  const found = useResource(`${path}:${commit}`, () =>
    api.get<Blame>(`/projects/${project.id}/blame`, { path, commit }),
  );
  const text = useMemo(() => found.data?.blocks.flatMap((block) => block.lines).join('\n') ?? '', [found.data]);
  const { lines, plain } = useCodeLines(text, path);
  if (found.error) return <Problem error={found.error} onRetry={found.reload} />;
  if (!found.data) return <Loading />;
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
