import { useState } from 'react';
import { api } from '../../api/client';
import { rehearsed } from '../../api/forecast';
import type { FileChange, FileDiff, Preview, Project } from '../../api/types';
import { useI18n } from '../../i18n';
import { useResource } from '../../lib/useResource';
import { useKit } from '../../parts/kit';
import { ChangedFiles } from '../files/ChangedFiles';
import { Difference } from '../submodules/StepView';

interface MergePreview extends Preview {
  merge_files?: FileChange[];
}

/** A file in the simulated merge, including conflicts before any hand edits. */
export function MergeFiles({ project, data }: { project: Project; data: MergePreview }) {
  const { t } = useI18n();
  const { Disclose, Loading, Problem, names } = useKit();
  const [picked, select] = useState<FileChange | null>(null);
  const { source, merge_files: files = [], seen } = data;
  const diff = useResource(picked ? `${seen}:${source}:${picked.path}` : null, () =>
    api.get<FileDiff>(`/projects/${project.id}/integrate/diff`, {
      source, path: picked!.path, old_path: picked!.old_path,
    }, rehearsed(seen)),
  );
  if (data.advice.strategy === 'nothing') return null;
  if (data.advice.reason === 'unrelated_history' || !data.merge_files) {
    return <p className={names.muted}>{t('integrate.merge_files')} · {t('switcher.unconfirmed')}</p>;
  }
  if (!files.length) return <p className={names.muted}>{t('integrate.same_files')}</p>;
  const deleted = files.filter(({ kind }) => kind === 'deleted').length;
  return (
    <Disclose summary={t('integrate.show_files', { count: files.length })}>
      <div className={names.stack}>
        {deleted > 0 && <p className={names.muted}>{t('integrate.removals', { count: deleted })}</p>}
        <ChangedFiles
          title={t('integrate.merge_files')}
          label={t('integrate.merge_files')}
          files={files}
          selected={picked?.path ?? null}
          onSelect={select}
        />
        {diff.loading && <Loading />}
        {diff.error && <Problem error={diff.error} onRetry={diff.reload} />}
        {diff.data && <Difference project={project} diff={diff.data} />}
      </div>
    </Disclose>
  );
}
