import { FolderOpen } from 'lucide-react';
import { api } from '../api/client';
import { useI18n } from '../i18n';
import { useResource } from '../lib/useResource';
import { useAction } from '../logic/shell';
import { useKit } from '../parts/kit';

interface Paths {
  data: string;
  settings: string;
}

/** Where this program keeps its files, with a way to look at them. */
export function Folders() {
  const { t } = useI18n();
  const { Button, Choice } = useKit();
  const { busy, run } = useAction();
  const paths = useResource('folders', () => api.get<Paths>('/folders')).data;
  if (!paths) return null;
  // Both are the same folder on some systems.
  const names = paths.data === paths.settings ? (['data'] as const) : (['data', 'settings'] as const);
  return names.map((name) => (
    <Choice
      key={name}
      label={t(`settings.folder_${name}`)}
      hint={<span className="break-anywhere">{paths[name]}</span>}
    >
      <Button
        icon={FolderOpen}
        busy={busy === name}
        label={t('settings.folder_open', { folder: t(`settings.folder_${name}`) })}
        onClick={() => void run(name, () => api.post(`/folders/${name}/open`))}
      >
        {t('settings.folder_button')}
      </Button>
    </Choice>
  ));
}
