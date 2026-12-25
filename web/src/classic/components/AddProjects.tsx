import { FolderSearch, Import } from 'lucide-react';
import type { Project } from '../../api/types';
import { useI18n } from '../../i18n';
import { useAddProjects } from '../../logic/projects';
import { TakeoverOffer } from '../../features/takeover/Entries';
import { Button, Dialog, Field } from './ui';

interface Props {
  sublimeMerge: boolean;
  onClose: () => void;
  onAdded: (projects: Project[]) => void;
}

export function AddProjects({ sublimeMerge, onClose, onAdded }: Props) {
  const { t } = useI18n();
  const { folder, setFolder, found, empty, chosen, toggle, scan, importSublime, add, busy } = useAddProjects(onAdded);
  return (
    <Dialog
      title={t('add.title')}
      onClose={onClose}
      footer={
        found &&
        !empty && (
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
            <input
              data-focus
              className="input mono"
              value={folder}
              spellCheck={false}
              placeholder={t('add.folder_example')}
              onChange={(event) => setFolder(event.target.value)}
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
      {empty && <TakeoverOffer folder={empty} />}
      {found && !empty && (
        <fieldset className="checklist">
          <legend>{t('add.found', { count: found.length })}</legend>
          {found.map((item) => (
            <label key={item.path}>
              <input
                type="checkbox"
                checked={item.added || chosen.has(item.path)}
                disabled={item.added}
                onChange={() => toggle(item.path)}
              />
              <span className="mono">{item.path}</span>
              {item.added && <span className="muted">{t('add.already')}</span>}
            </label>
          ))}
        </fieldset>
      )}
    </Dialog>
  );
}
