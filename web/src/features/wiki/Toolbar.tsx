import { ArrowUpDown, FolderGit2, Plus } from 'lucide-react';
import type { WikiPlace } from '../../api/types';
import { useI18n } from '../../i18n';
import type { WikiState } from '../../logic/wiki';
import { useKit } from '../../parts/kit';
import { GitHubLink } from '../../parts/OutLink';

/** Which wiki, and what can be done with all of it, in one row. */
export function Toolbar({ state }: { state: WikiState }) {
  const { t } = useI18n();
  const { Button, IconButton, Note, Views, names, useShowRight } = useKit();
  const showRight = useShowRight();
  const { data } = state.wiki;
  const hosted = state.place === 'github';
  const folders = data ? [...new Set([data.folder, ...data.folders])] : [];
  return (
    <div className={names.stack}>
      <div className="wiki-bar">
        <Views
          label={t('wiki.source')}
          value={state.place}
          options={[
            { id: 'project', label: t('wiki.source_project') },
            { id: 'github', label: 'GitHub' },
          ]}
          onChange={(place) => state.setPlace(place as WikiPlace)}
        />
        {data?.here && (
          <span className="wiki-bar__do">
            {hosted && (
              <IconButton icon={ArrowUpDown} label={t('wiki.sync')} busy={state.busy === 'sync'} onClick={() => void state.sync()} />
            )}
            {hosted && data.url && <GitHubLink href={data.url} label={t('hub.open_page')} />}
            <Button
              icon={Plus}
              label={t('wiki.new_page')}
              onClick={() => {
                state.startCreating();
                showRight();
              }}
            >
              <span className="wiki-bar__new">{t('wiki.new_page')}</span>
            </Button>
          </span>
        )}
      </div>
      {!hosted && folders.length > 1 && (
        <select
          className={names.input}
          aria-label={t('wiki.folder')}
          value={data!.folder}
          onChange={(event) => void state.chooseFolder(event.target.value)}
        >
          {folders.map((folder) => (
            <option key={folder} value={folder}>
              {folder || t('wiki.whole_project')}
            </option>
          ))}
        </select>
      )}
      {hosted && data && (data.ahead > 0 || data.behind > 0) && (
        <p className={names.muted}>{t('wiki.apart', { ahead: data.ahead, behind: data.behind })}</p>
      )}
      {state.conflict && (
        <Note>
          {t('wiki.conflict')}{' '}
          <Button kind="quiet" icon={FolderGit2} busy={state.busy === 'project'} onClick={() => void state.openAsProject()}>
            {t('wiki.open_as_project')}
          </Button>
        </Note>
      )}
    </div>
  );
}
