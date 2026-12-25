import { useState, type ComponentType, type ReactNode } from 'react';
import type { FileDiff, Project } from '../../api/types';
import { useI18n } from '../../i18n';
import { formatOf, hasSource, type Format } from '../../lib/formats';
import { useContents, type ChangedFile, type Contents } from '../../logic/content';
import { useKit } from '../../parts/kit';
import { part } from '../../parts/part';
import { FileProblem } from '../files/TooLarge';
import { StepView } from '../submodules/StepView';

export interface PreviewProps extends Contents {
  project: Project;
  file: ChangedFile;
  /** A heading to begin at, in a text that has some. */
  heading?: string;
}

// Each kind is loaded when it is needed: most files are plain text.
const Archive = part(() => import('./Archive'));
const PREVIEWS: Record<Exclude<Format, 'archive'>, ComponentType<PreviewProps>> = {
  markdown: part(() => import('./Markdown')),
  diagram: part(() => import('./Diagram')),
  svg: part(() => import('./Picture')),
  image: part(() => import('./Picture')),
  audio: part(() => import('./Media')),
  video: part(() => import('./Media')),
  pdf: part(() => import('./Pdf')),
  word: part(() => import('./Office')),
  slides: part(() => import('./Office')),
  sheets: part(() => import('./Sheets')),
};

const KEY = 'owo-file-view';

/**
 * A changed file, either as what it is meant to be (a picture, a page) or as
 * its lines. `children` are the lines, which each interface draws itself. With
 * `diff`, a submodule is told from a file.
 */
export function FileContent({
  project,
  file,
  diff,
  heading,
  children,
}: {
  project: Project;
  file: ChangedFile;
  diff?: FileDiff;
  heading?: string;
  children: ReactNode;
}) {
  const { t } = useI18n();
  const { Views } = useKit();
  const [view, setView] = useState(() => localStorage.getItem(KEY) ?? 'preview');
  if (diff?.submodule) return <StepView project={project} step={diff.submodule} />;
  const format = formatOf(file.path);
  if (!format) return children;
  // Only its list is loaded, not all of its bytes.
  if (format === 'archive') return <Archive project={project} file={file} />;
  const choice = hasSource(file.path);
  const change = (next: string) => {
    setView(next);
    localStorage.setItem(KEY, next);
  };
  return (
    <div className="file-content">
      {choice && (
        <div className="file-content__bar">
          <Views
            label={t('preview.views')}
            value={view}
            options={[
              { id: 'preview', label: t('preview.preview') },
              { id: 'source', label: t('preview.source') },
            ]}
            onChange={change}
          />
        </div>
      )}
      {choice && view === 'source' ? children : <Preview {...{ project, file, heading, format }} />}
    </div>
  );
}

function Preview({
  project,
  file,
  heading,
  format,
}: {
  project: Project;
  file: ChangedFile;
  heading?: string;
  format: Exclude<Format, 'archive'>;
}) {
  const { t } = useI18n();
  const { Loading } = useKit();
  const contents = useContents(project, file);
  if (contents.error) return <FileProblem {...{ project, file }} error={contents.error} onRetry={contents.reload} />;
  if (!contents.data) return <Loading />;
  if (contents.data.elsewhere) return <p className="preview-note">{t('preview.lfs')}</p>;
  const Shown = PREVIEWS[format];
  return <Shown {...{ project, file, heading }} {...contents.data} />;
}
