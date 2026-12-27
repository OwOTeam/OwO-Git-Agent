import { FileQuestion, X } from 'lucide-react';
import { useMemo, useRef } from 'react';
import type { Project } from '../../api/types';
import { useI18n } from '../../i18n';
import { formatOf, hasSource } from '../../lib/formats';
import type { ChangedFile } from '../../logic/content';
import { useProjectFile } from '../../logic/files';
import { NoFind, useFindable } from '../../logic/find';
import { FileIcon } from '../../parts/FileIcon';
import { useKit } from '../../parts/kit';
import { FindBar, FindButton, FindLoading } from '../find/FindBar';
import { Reason } from '../ignore/Reason';
import { FileContent } from '../preview/FileContent';
import { EditActions, Editor, Refused } from './TextPane';
import { FileProblem, TooLarge } from './TooLarge';

interface Props {
  project: Project;
  path: string;
  /** A heading to begin at. */
  heading?: string;
  onClose: () => void;
}

/** One file of the project: to read, and to change if it is text. */
export function FileView({ project, path, heading, onClose }: Props) {
  const { t, size } = useI18n();
  const { Button, Empty, Page, Tag, names } = useKit();
  const state = useProjectFile(project, path);
  const { data, error } = state.file;
  const body = useRef<HTMLDivElement>(null);
  const waiting = useFindable(body, { slot: 'file', fileKey: `${project.id}:${path}` });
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
            {text && <EditActions {...{ state, project, path }} />}
            {data && (format || text) && <FindButton slot="file" />}
            <Button kind="quiet" icon={X} label={t('file.close', { path })} onClick={onClose}>
              {t('common.close')}
            </Button>
          </div>
          <Reason project={project} path={path} />
        </header>
        <Refused state={state} />
        {error && !data && <FileProblem {...{ project, error }} file={shown} onRetry={state.file.reload} />}
        {state.file.loading && <FindLoading target={waiting} />}
        {data && (
          <>
            <FindBar slot="file" />
            <div className="file-page__body" ref={body}>
              {format && !(state.editing && hasSource(path)) ? (
                <FileContent project={project} file={shown} heading={heading}>
                  {editor}
                </FileContent>
              ) : text ? (
                editor
              ) : data.tooLarge ? (
                <TooLarge project={project} file={shown} />
              ) : (
                <Empty icon={FileQuestion} title={t('file.binary')}>
                  <NoFind slot="file" />
                  <p className={names.muted}>{size(data.size)}</p>
                </Empty>
              )}
            </div>
          </>
        )}
      </div>
    </Page>
  );
}
