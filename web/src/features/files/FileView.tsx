import { FileQuestion, X } from 'lucide-react';
import { useMemo } from 'react';
import type { Project } from '../../api/types';
import { useI18n } from '../../i18n';
import { formatOf, hasSource } from '../../lib/formats';
import type { ChangedFile } from '../../logic/content';
import { useProjectFile } from '../../logic/files';
import { FileIcon } from '../../parts/FileIcon';
import { useKit } from '../../parts/kit';
import { FileContent } from '../preview/FileContent';
import { EditActions, Editor, Refused } from './TextPane';

interface Props {
  project: Project;
  path: string;
  refresh: () => Promise<void>;
  onClose: () => void;
}

/** One file of the project: to read, and to change if it is text. */
export function FileView({ project, path, refresh, onClose }: Props) {
  const { t, size } = useI18n();
  const { Button, Empty, Loading, Page, Problem, Tag, names } = useKit();
  const state = useProjectFile(project, path, refresh);
  const { data, error } = state.file;
  const cut = path.lastIndexOf('/') + 1;
  // Pictures, tables and so on are shown as what they are, not as bytes.
  const shown = useMemo<ChangedFile>(
    () => ({ path, before: null, after: { path, place: 'folder' }, version: data?.version ?? '' }),
    [path, data?.version],
  );
  const format = formatOf(path);
  const text = state.text !== null;
  const editor = <Editor state={state} path={path} wrap={format === 'markdown'} />;
  return (
    <Page label={path}>
      <div className="file-page">
        <header className="file-page__head">
          <h2 title={path}>
            <FileIcon path={path} size={20} />
            <span>
              <span className={names.muted}>{path.slice(0, cut)}</span>
              {path.slice(cut)}
            </span>
          </h2>
          {state.changed && <Tag tone="warning">{t('file.unsaved')}</Tag>}
          <div className="file-page__do">
            {text && <EditActions state={state} />}
            <Button kind="quiet" icon={X} label={t('file.close', { path })} onClick={onClose}>
              {t('common.close')}
            </Button>
          </div>
        </header>
        <Refused state={state} />
        {error && !data && <Problem error={error} onRetry={state.file.reload} />}
        {state.file.loading && <Loading />}
        {data && (
          <div className="file-page__body">
            {format && !(state.editing && hasSource(path)) ? (
              <FileContent project={project} file={shown}>
                {editor}
              </FileContent>
            ) : text ? (
              editor
            ) : (
              <Empty icon={FileQuestion} title={t(data.tooLarge ? 'file.too_large' : 'file.binary')}>
                <p className={names.muted}>{size(data.size)}</p>
              </Empty>
            )}
          </div>
        )}
      </div>
    </Page>
  );
}
