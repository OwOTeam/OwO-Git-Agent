import { FolderGit2, FolderSearch, RefreshCw } from 'lucide-react';
import type { Summary } from '../../../../api/types';
import { useI18n } from '../../../../i18n';
import { useKit } from '../../../../parts/kit';
import { ProjectStates } from '../../../../parts/ProjectStates';
import { Tick } from '../../../../parts/Tick';
import { Moving, type SceneProps } from '../parts';
import { DEMO_FOLDER, PROJECT } from '../sample';

const summary = (id: string, more: Partial<Summary> = {}): Summary => ({
  id,
  error: null,
  head: 'a1b2c3d',
  branch: 'main',
  upstream: null,
  upstream_gone: false,
  has_remotes: false,
  ahead: 0,
  behind: 0,
  changed: 0,
  staged: 0,
  modified: 0,
  untracked: 0,
  conflicts: 0,
  unpublished: false,
  operation: null,
  submodules: false,
  fetched_at: null,
  fetch_error: null,
  leaks: { urgent: 0, pressing: 0, due: false },
  transferring: false,
  ...more,
});
const PROJECTS = [
  summary(PROJECT, { modified: 3, behind: 2, upstream: 'origin/main', has_remotes: true }),
  summary('garden-notes'),
  summary('photo-frame', { ahead: 1, upstream: 'origin/main', has_remotes: true }),
  summary('weather-lamp', { branch: 'sensor', conflicts: 1 }),
];

/** Looks for projects in a folder, and then the list says what waits in each. */
export function ProjectsScene({ step, beat, still }: SceneProps) {
  const { t } = useI18n();
  const { Button, Field, IconButton, names } = useKit();
  const isFound = step > 0 || beat > 1;
  const isListed = step > 0 && (beat > 0 || still);
  return (
    <Moving moment={`${isFound}${isListed}`} className="film-middle">
      {!isListed ? (
        <div className="film-card film-find">
          <h3 data-key="title">{t('guide.projects')}</h3>
          <div className="film-find__form">
            <Field label={t('add.folder')}>
              <input className={names.input} readOnly value={DEMO_FOLDER} tabIndex={-1} />
            </Field>
            {isFound && <IconButton icon={RefreshCw} label={t('guide.search_projects')} onClick={() => {}} />}
          </div>
          {isFound && (
            <div className={names.stack}>
              <div className={names.row}>
                <strong>{t('add.selection', { selected: PROJECTS.length, total: PROJECTS.length })}</strong>
                <Button kind="quiet" disabled>{t('add.select_all')}</Button>
                <Button kind="quiet">{t('add.clear')}</Button>
              </div>
              <span className={names.mono}>{DEMO_FOLDER}</span>
              <ul className="film-found">
                {PROJECTS.map(({ id }) => (
                  <li key={id} data-key={`project ${id}`}>
                    <label className={names.check}><Tick type="checkbox" checked readOnly /> <strong>{id}</strong></label>
                  </li>
                ))}
              </ul>
            </div>
          )}
          <div className="film-find__end">
            <Button>{t('guide.not_now')}</Button>
            {isFound ? (
              <span data-at="add"><Button kind="primary">{t('guide.add', { count: PROJECTS.length })}</Button></span>
            ) : (
              <span data-at="search"><Button kind="primary" icon={FolderSearch}>{t('guide.search_projects')}</Button></span>
            )}
          </div>
        </div>
      ) : (
        <div className="film-card film-side">
          <h3 data-key="title">{t('sidebar.label')}</h3>
          <ul>
            {PROJECTS.map((one, at) => (
              <li key={one.id} data-key={`project ${one.id}`} aria-current={at === 0 || undefined}>
                <FolderGit2 size={20} aria-hidden />
                <div>
                  <strong>{one.id}</strong>
                  <span className={names.muted}>{one.branch}</span>
                  <ProjectStates summary={one} />
                </div>
              </li>
            ))}
          </ul>
        </div>
      )}
    </Moving>
  );
}
