import type { Project } from '../../api/types';
import { useI18n } from '../../i18n';
import { useAddProjects } from '../../logic/projects';
import { TakeoverOffer } from '../../features/takeover/Entries';
import { Btn, Field } from '../kit';

export function AddPanel({ sublimeMerge, onAdded }: { sublimeMerge: boolean; onAdded: (projects: Project[]) => void }) {
  const { t } = useI18n();
  const { folder, setFolder, found, empty, chosen, toggle, scan, importSublime, add, busy } = useAddProjects(onAdded);
  return (
    <>
      {sublimeMerge && !found && (
        <div className="card stack">
          <p>{t('add.sublime')}</p>
          <div className="row">
            <Btn busy={busy === 'sublime'} onClick={importSublime}>
              {t('add.sublime_button')}
            </Btn>
          </div>
        </div>
      )}
      <form
        className="card stack"
        onSubmit={(event) => {
          event.preventDefault();
          void scan();
        }}
      >
        <Field label={t('add.folder')} hint={t('add.folder_hint')}>
          <span className="inline">
            <input
              value={folder}
              spellCheck={false}
              placeholder={t('add.folder_example')}
              onChange={(event) => setFolder(event.target.value)}
            />
            <Btn type="submit" disabled={!folder.trim()} busy={busy === 'scan'}>
              {t('add.search')}
            </Btn>
          </span>
        </Field>
      </form>
      {empty && <TakeoverOffer folder={empty} />}
      {found && !empty && (
        <div className="card stack" role="group" aria-labelledby="found-title">
          <h3 id="found-title">{t('add.found', { count: found.length })}</h3>
          <div className="checks scroll">
            {found.map((item) => (
              <label key={item.path} className="pick">
                <input
                  type="checkbox"
                  checked={item.added || chosen.has(item.path)}
                  disabled={item.added}
                  onChange={() => toggle(item.path)}
                />
                <span className="mono prose">
                  {item.path}
                  {item.added && ` (${t('add.already')})`}
                </span>
              </label>
            ))}
          </div>
          <div className="row">
            <Btn kind="primary" className="end" disabled={!chosen.size} busy={busy === 'add'} onClick={add}>
              {t('add.confirm', { count: chosen.size })}
            </Btn>
          </div>
        </div>
      )}
    </>
  );
}
