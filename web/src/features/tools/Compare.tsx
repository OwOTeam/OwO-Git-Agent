import { Equal } from 'lucide-react';
import { useState } from 'react';
import { api } from '../../api/client';
import type { Comparison, FileDiff, Project } from '../../api/types';
import { useI18n } from '../../i18n';
import { useResource } from '../../lib/useResource';
import { useKit } from '../../parts/kit';

/** What `to` has that `from` does not: commits, and the changes in files. */
export function Compare({ project, from, to }: { project: Project; from: string; to: string }) {
  const { t, ago } = useI18n();
  const { Card, Diff, Empty, Files, Loading, Problem, names } = useKit();
  const [path, setPath] = useState<string | null>(null);
  const base = `/projects/${project.id}/compare`;
  const found = useResource(`${from}:${to}`, () => api.get<Comparison>(base, { from, to }));
  const file = found.data?.files.find((item) => item.path === path) ?? found.data?.files[0];
  const diff = useResource(file ? `${from}:${to}:${file.path}` : null, () =>
    api.get<FileDiff>(`${base}/diff`, { from, to, path: file!.path, old_path: file!.old_path }),
  );
  if (found.error) return <Problem error={found.error} onRetry={found.reload} />;
  if (!found.data) return <Loading />;
  const { ahead, behind, commits, files } = found.data;
  if (!ahead && !behind) return <Empty icon={Equal} title={t('compare.same')} />;
  return (
    <>
      <p>{t('compare.numbers', { from, to, ahead, behind })}</p>
      {commits.length > 0 && (
        <Card title={t('compare.commits', { count: ahead })}>
          <ul className="plain-list">
            {commits.map((commit) => (
              <li key={commit.id}>
                <span className="plain-list__text">{commit.subject}</span>
                <span className={names.muted}>
                  {commit.author} · {ago(commit.date)} · <span className={names.mono}>{commit.id.slice(0, 8)}</span>
                </span>
              </li>
            ))}
          </ul>
          {ahead > commits.length && (
            <p className={names.muted}>{t('compare.more', { count: ahead - commits.length })}</p>
          )}
        </Card>
      )}
      {files.length > 0 && (
        <Card title={t('compare.files', { count: files.length })}>
          <Files
            label={t('history.files')}
            files={files}
            selected={file?.path ?? null}
            onSelect={(item) => setPath(item.path)}
          />
        </Card>
      )}
      {diff.error && <Problem error={diff.error} onRetry={diff.reload} />}
      {diff.data && <Diff diff={diff.data} />}
    </>
  );
}
