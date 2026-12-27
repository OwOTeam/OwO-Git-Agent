import { Equal } from 'lucide-react';
import { useRef, useState } from 'react';
import { api } from '../../api/client';
import type { Comparison, FileDiff, Project } from '../../api/types';
import { useI18n } from '../../i18n';
import { useResource } from '../../lib/useResource';
import { useFindable } from '../../logic/find';
import { useKit } from '../../parts/kit';
import { ChangedFiles } from '../files/ChangedFiles';
import { FindBar, FindLoading } from '../find/FindBar';
import { Difference } from '../submodules/StepView';

const short = (name: string) => (/^[0-9a-f]{40,64}$/.test(name) ? name.slice(0, 8) : name);

/**
 * What `to` has that `from` does not: commits, and the changes in files. If it
 * has nothing of its own, what it is missing is shown instead.
 */
export function Compare({ project, from, to }: { project: Project; from: string; to: string }) {
  const { t, ago } = useI18n();
  const { Card, Empty, Problem, names } = useKit();
  const [path, setPath] = useState<string | null>(null);
  const diffArea = useRef<HTMLDivElement>(null);
  const base = `/projects/${project.id}/compare`;
  const found = useResource(`${from}:${to}`, () => api.get<Comparison>(base, { from, to }));
  const turned = found.data?.ahead === 0 && found.data.behind > 0;
  const back = useResource(turned ? `${to}:${from}` : null, () => api.get<Comparison>(base, { from: to, to: from }));
  const shown = turned ? back : found;
  const sides = turned ? { from: to, to: from } : { from, to };
  const file = shown.data?.files.find((item) => item.path === path) ?? shown.data?.files[0];
  const waiting = useFindable(diffArea, {
    slot: 'compare',
    fileKey: `${sides.from}:${sides.to}:${file?.path ?? ''}`,
    requestKey: `${project.id}:${from}:${to}:${path ?? ''}`,
  });
  const diff = useResource(file ? `${sides.from}:${sides.to}:${file.path}` : null, () =>
    api.get<FileDiff>(`${base}/diff`, { ...sides, path: file!.path, old_path: file!.old_path }),
  );
  const failed = found.error ? found : shown;
  if (failed.error) return <Problem error={failed.error} onRetry={failed.reload} />;
  if (!found.data || !shown.data) return <FindLoading target={waiting} />;
  if (!found.data.ahead && !found.data.behind) return <Empty icon={Equal} title={t('compare.same')} />;
  const { ahead, commits, files } = shown.data;
  return (
    <>
      <p>
        {t('compare.numbers', { from: short(from), to: short(to), ahead: found.data.ahead, behind: found.data.behind })}
      </p>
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
        <Card>
          <ChangedFiles
            title={t('compare.files', { count: files.length })}
            files={files}
            selected={file?.path ?? null}
            onSelect={(item) => setPath(item.path)}
          />
        </Card>
      )}
      {diff.error && <Problem error={diff.error} onRetry={diff.reload} />}
      {diff.loading && <FindLoading target={waiting} />}
      {diff.data && (
        <>
          <FindBar slot="compare" sticky />
          <div className="find-scope" ref={diffArea}>
            <Difference project={project} diff={diff.data} />
          </div>
        </>
      )}
    </>
  );
}
