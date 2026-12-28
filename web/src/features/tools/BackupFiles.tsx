import { useState } from 'react';
import { api } from '../../api/client';
import type { Comparison, FileDiff, Project } from '../../api/types';
import { useI18n } from '../../i18n';
import { useResource } from '../../lib/useResource';
import type { BackupView } from '../../logic/branches';
import { useKit } from '../../parts/kit';
import { ChangedFiles } from '../files/ChangedFiles';
import { PathList } from '../files/PathList';
import { Difference } from '../submodules/StepView';

interface Props {
  project: Project;
  backup: BackupView;
  /** Only moving a branch changes the folder from this commit to the saved one. */
  from: string | null;
}

export function BackupFiles({ project, backup, from }: Props) {
  const { t } = useI18n();
  const { Disclose, names } = useKit();
  const saved = <SavedFiles {...{ project, backup }} />;
  return (
    <div className={names.stack}>
      {from ? (
        <>
          <MovingFiles project={project} from={from} to={backup.commit} />
          <Disclose summary={t('backup.saved_commit')}>{saved}</Disclose>
        </>
      ) : saved}
      <p className={`${names.muted} break-anywhere`} data-copyable>
        {backup.action === 'discard' && backup.subject === 'Discarded changes' ? t('backup.before_discard') : backup.subject}
        {' · '}<span className={names.mono}>{backup.commit}</span>
      </p>
    </div>
  );
}

function MovingFiles({ project, from, to }: { project: Project; from: string; to: string }) {
  const { t } = useI18n();
  const { Loading, Problem, names } = useKit();
  const [path, pick] = useState<string | null>(null);
  const base = `/projects/${project.id}/compare`;
  const compared = useResource(`${base}:${from}:${to}`, () => api.get<Comparison>(base, { from, to, direct: true }));
  const files = compared.data?.files;
  const file = files?.find((one) => one.path === path);
  const diff = useResource(file ? `${base}:${from}:${to}:${path}` : null, () =>
    api.get<FileDiff>(`${base}/diff`, { from, to, direct: true, path, old_path: file!.old_path }),
  );
  if (compared.error) return <Problem error={compared.error} onRetry={compared.reload} />;
  if (!files) return <Loading />;
  if (!files.length) return <p className={names.muted}>{t('diff.empty')}</p>;
  return (
    <>
      <ChangedFiles
        title={t('backup.affected')}
        label={t('backup.affected')}
        files={files}
        selected={path}
        onSelect={(one) => pick(one.path)}
      />
      {diff.error && <Problem error={diff.error} onRetry={diff.reload} />}
      {diff.loading && <Loading />}
      {diff.data && <Difference project={project} diff={diff.data} />}
    </>
  );
}

function SavedFiles({ project, backup }: Omit<Props, 'from'>) {
  const { t } = useI18n();
  const { Loading, Problem, names } = useKit();
  const [path, pick] = useState<string | null>(null);
  const files = backup.files;
  const file = files?.find((one) => one.path === path);
  const diff = useResource(file ? `${project.id}:${file.commit}:${file.path}` : null, () =>
    api.get<FileDiff>(`/projects/${project.id}/commits/${file!.commit}/diff`, { path: file!.path }),
  );
  return (
    <div className={names.stack}>
      {files?.length ? (
        <PathList
          title={t('archive.files', { count: files.length })}
          label={t('backup.title')}
          files={files}
          selected={path}
          onSelect={(one) => pick(one.path)}
          note={({ added, removed }) => (
            <span className={names.mono}>{added === null || removed === null ? '—' : `+${added} −${removed}`}</span>
          )}
        />
      ) : <p className={names.muted}>{t(files ? 'history.no_files' : 'backup.unknown')}</p>}
      {diff.error && <Problem error={diff.error} onRetry={diff.reload} />}
      {diff.loading && <Loading />}
      {diff.data && <Difference project={project} diff={diff.data} />}
    </div>
  );
}
