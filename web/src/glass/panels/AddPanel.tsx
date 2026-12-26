import type { Project } from '../../api/types';
import { useI18n } from '../../i18n';
import { useAddProjects } from '../../logic/projects';
import { FolderField } from '../../features/FolderField';
import { Found } from '../../features/Found';
import { Btn, Field } from '../kit';
import { Tick } from '../../parts/Tick';

export function AddPanel({ sublimeMerge, onAdded }: { sublimeMerge: boolean; onAdded: (projects: Project[]) => void }) {
  const { t } = useI18n();
  const state = useAddProjects(onAdded);
  const { folder, setFolder, pick, found, fresh, chosen, toggle, scan, importSublime, add, busy } = state;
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
            <FolderField value={folder} placeholder={t('add.folder_example')} onText={setFolder} onPick={pick} />
            <Btn type="submit" disabled={!folder.trim()} busy={busy === 'scan'}>
              {t('add.search')}
            </Btn>
          </span>
        </Field>
      </form>
      <Found state={state}>
        <div className="card stack">
          <div className="checks scroll" tabIndex={state.listFocus}>
            {found?.map((item) => (
              <label key={item.path} className="pick">
                <Tick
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
          {fresh > 0 && (
            <div className="row">
              <Btn kind="primary" className="end" disabled={!chosen.size} busy={busy === 'add'} onClick={add}>
                {t('add.confirm', { count: chosen.size })}
              </Btn>
            </div>
          )}
        </div>
      </Found>
    </>
  );
}
