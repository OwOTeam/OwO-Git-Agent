import { useState } from 'react';
import { api } from '../../api/client';
import type { FileDiff, Project } from '../../api/types';
import { useI18n } from '../../i18n';
import { useResource } from '../../lib/useResource';
import type { BackupView } from '../../logic/branches';
import { useKit } from '../../parts/kit';
import { PathList } from '../files/PathList';
import { Difference } from '../submodules/StepView';

export function BackupFiles({ project, backup }: { project: Project; backup: BackupView }) {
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
      <p className={`${names.muted} break-anywhere`} data-copyable>
        {backup.subject} · <span className={names.mono}>{backup.commit}</span>
      </p>
    </div>
  );
}
