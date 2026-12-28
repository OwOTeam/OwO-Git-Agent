import { FolderSearch, Import } from 'lucide-react';
import type { Project } from '../../api/types';
import { useI18n } from '../../i18n';
import { useAddProjects } from '../../logic/projects';
import { FolderField } from '../../features/FolderField';
import { ProjectChoices } from '../../features/guide/ProjectChoices';
import { Btn, Field } from '../kit';
import { SheetBody } from '../Sheet';

interface Props {
  sublimeMerge: boolean;
  onClose: () => void;
  onAdded: (projects: Project[]) => void;
}

export function AddPanel({ sublimeMerge, onClose, onAdded }: Props) {
  const { t } = useI18n();
  const state = useAddProjects(onAdded);
  const { folder, setFolder, pick, fresh, chosen, scan, importSublime, add, busy } = state;
  return (
    <>
      <SheetBody>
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
              <Btn type="submit" icon={FolderSearch} disabled={!folder.trim() || busy === 'add'} busy={busy === 'scan'}>
                {t('add.search')}
              </Btn>
            </span>
          </Field>
        </form>
        {sublimeMerge && (
          <div className="card stack">
            <p>{t('add.sublime')}</p>
            <div className="row">
              <Btn icon={Import} disabled={busy === 'add'} busy={busy === 'sublime'} onClick={importSublime}>
                {t('add.sublime_button')}
              </Btn>
            </div>
          </div>
        )}
        <ProjectChoices state={state} />
      </SheetBody>
      {fresh > 0 && (
        <footer className="window-f">
          <Btn onClick={onClose}>{t('common.cancel')}</Btn>
          <Btn kind="primary" disabled={!chosen.size || (busy !== null && busy !== 'add')} busy={busy === 'add'} onClick={add}>
            {t('add.confirm', { count: chosen.size })}
          </Btn>
        </footer>
      )}
    </>
  );
}
