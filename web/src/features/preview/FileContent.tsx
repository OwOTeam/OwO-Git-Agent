import { lazy, Suspense, useState, type ReactNode } from 'react';
import type { Project } from '../../api/types';
import { useI18n } from '../../i18n';
import { formatOf, hasSource, type Format } from '../../lib/formats';
import { useContents, type ChangedFile, type Contents } from '../../logic/content';
import { useKit } from '../../parts/kit';
import { FileProblem } from '../files/TooLarge';

export interface PreviewProps extends Contents {
  project: Project;
  file: ChangedFile;
}

// Each kind is loaded when it is needed: most files are plain text.
const Archive = lazy(() => import('./Archive'));
const PREVIEWS: Record<Exclude<Format, 'archive'>, ReturnType<typeof lazy<(props: PreviewProps) => ReactNode>>> = {
  markdown: lazy(() => import('./Markdown')),
  diagram: lazy(() => import('./Diagram')),
  svg: lazy(() => import('./Picture')),
  image: lazy(() => import('./Picture')),
  audio: lazy(() => import('./Media')),
  video: lazy(() => import('./Media')),
  pdf: lazy(() => import('./Pdf')),
  word: lazy(() => import('./Office')),
  slides: lazy(() => import('./Office')),
  sheets: lazy(() => import('./Sheets')),
};

const KEY = 'owo-file-view';

/**
 * A changed file, either as what it is meant to be (a picture, a page) or as
 * its lines. `children` are the lines, which each interface draws itself.
 */
export function FileContent({ project, file, children }: { project: Project; file: ChangedFile; children: ReactNode }) {
  const { t } = useI18n();
  const { Views } = useKit();
  const [view, setView] = useState(() => localStorage.getItem(KEY) ?? 'preview');
  const format = formatOf(file.path);
  if (!format) return children;
  if (format === 'archive') return <Packed project={project} file={file} />;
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
      {choice && view === 'source' ? children : <Preview project={project} file={file} format={format} />}
    </div>
  );
}

/** Only its list is loaded, not all of its bytes. */
function Packed(props: { project: Project; file: ChangedFile }) {
  const { Loading } = useKit();
  return (
    <Suspense fallback={<Loading />}>
      <Archive {...props} />
    </Suspense>
  );
}

function Preview({
  project,
  file,
  format,
}: {
  project: Project;
  file: ChangedFile;
  format: Exclude<Format, 'archive'>;
}) {
  const { t } = useI18n();
  const { Loading } = useKit();
  const contents = useContents(project, file);
  if (contents.error) return <FileProblem {...{ project, file }} error={contents.error} onRetry={contents.reload} />;
  if (!contents.data) return <Loading />;
  if (contents.data.elsewhere) return <p className="preview-note">{t('preview.lfs')}</p>;
  const Shown = PREVIEWS[format];
  return (
    <Suspense fallback={<Loading />}>
      <Shown project={project} file={file} {...contents.data} />
    </Suspense>
  );
}
