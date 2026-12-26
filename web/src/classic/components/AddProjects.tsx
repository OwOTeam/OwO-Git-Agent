import { FolderSearch, Import } from 'lucide-react';
import type { Project } from '../../api/types';
import { useI18n } from '../../i18n';
import { useAddProjects } from '../../logic/projects';
import { FolderField } from '../../features/FolderField';
import { Found } from '../../features/Found';
import { Button, Dialog, Field } from './ui';
import { Tick } from '../../parts/Tick';

interface Props {
  sublimeMerge: boolean;
  onClose: () => void;
  onAdded: (projects: Project[]) => void;
}

export function AddProjects({ sublimeMerge, onClose, onAdded }: Props) {
  const { t } = useI18n();
  const state = useAddProjects(onAdded);
  const { folder, setFolder, pick, found, fresh, chosen, toggle, scan, importSublime, add, busy } = state;
  return (
    <Dialog
      title={t('add.title')}
      onClose={onClose}
      footer={
        fresh > 0 && (
          <>
            <Button onClick={onClose}>{t('common.cancel')}</Button>
            <Button tone="primary" disabled={!chosen.size} busy={busy === 'add'} onClick={add}>
              {t('add.confirm', { count: chosen.size })}
            </Button>
          </>
        )
      }
    >
      <form
        className="stack"
        onSubmit={(event) => {
          event.preventDefault();
          void scan();
        }}
      >
        <Field label={t('add.folder')} hint={t('add.folder_hint')}>
          <span className="inline">
            <FolderField
              data-focus
              className="input mono"
              value={folder}
              placeholder={t('add.folder_example')}
              onText={setFolder}
              onPick={pick}
            />
            <Button type="submit" icon={FolderSearch} disabled={!folder.trim()} busy={busy === 'scan'}>
              {t('add.search')}
            </Button>
          </span>
        </Field>
      </form>
      {sublimeMerge && (
        <div className="callout">
          <p>{t('add.sublime')}</p>
          <Button icon={Import} busy={busy === 'sublime'} onClick={importSublime}>
            {t('add.sublime_button')}
          </Button>
        </div>
      )}
      <Found state={state}>
        <div className="checklist" tabIndex={state.listFocus}>
          {found?.map((item) => (
            <label key={item.path}>
              <Tick
                type="checkbox"
                checked={item.added || chosen.has(item.path)}
                disabled={item.added}
                onChange={() => toggle(item.path)}
              />
              <span className="mono">{item.path}</span>
              {item.added && <span className="muted">{t('add.already')}</span>}
            </label>
          ))}
        </div>
      </Found>
    </Dialog>
  );
}
