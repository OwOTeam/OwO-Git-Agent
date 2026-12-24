import { Copy, FileQuestion } from 'lucide-react';
import type { ApiError } from '../../api/client';
import type { Project } from '../../api/types';
import { useI18n } from '../../i18n';
import type { ChangedFile, Place } from '../../logic/content';
import { useCopy } from '../../logic/copy';
import { useFileFacts } from '../../logic/fileFacts';
import { useKit } from '../../parts/kit';
import { PlayOutside } from '../preview/PlayOutside';

interface Props {
  project: Project;
  file: ChangedFile;
}

/** What can still be said about a file whose content is not shown. */
export function TooLarge({ project, file }: Props) {
  const { t } = useI18n();
  const { Empty } = useKit();
  const { before, after, version } = file;
  const both = Boolean(before && after);
  return (
    <Empty icon={FileQuestion} title={t('file.too_large')}>
      {before && <Facts {...{ project, version }} place={before} title={both ? t('preview.before') : undefined} />}
      {after && <Facts {...{ project, version }} place={after} title={both ? t('preview.after') : undefined} />}
      {after && <PlayOutside project={project} place={after} />}
    </Empty>
  );
}

function Facts({
  project,
  place,
  version,
  title,
}: {
  project: Project;
  place: Place;
  version: string;
  title?: string;
}) {
  const { t, size: short, number } = useI18n();
  const { IconButton, names } = useKit();
  const copy = useCopy();
  const { size, md5, failed } = useFileFacts(project, place, version);
  return (
    <div className="file-facts">
      {title && <strong>{title}</strong>}
      <dl>
        <dt>{t('file.size')}</dt>
        <dd>
          {size === undefined ? '…' : short(size)}
          {size !== undefined && size >= 1000 && (
            <span className={names.muted}>{t('file.bytes', { count: size, number: number(size) })}</span>
          )}
        </dd>
        <dt>MD5</dt>
        <dd>
          {md5 ? (
            <>
              <span className={names.mono}>{md5}</span>
              <IconButton icon={Copy} label={t('file.copy_md5')} onClick={() => void copy(md5)} />
            </>
          ) : (
            <span className={names.muted} role="status">
              {t(failed ? 'file.md5_failed' : 'file.md5_running')}
            </span>
          )}
        </dd>
      </dl>
    </div>
  );
}

/** Why a file cannot be shown. */
export function FileProblem({ error, onRetry, ...props }: Props & { error: ApiError; onRetry?: () => void }) {
  const { Problem } = useKit();
  if (error.code === 'too_large') return <TooLarge {...props} />;
  return <Problem error={error} onRetry={onRetry} />;
}
