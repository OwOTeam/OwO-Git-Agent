import { FolderGit2 } from 'lucide-react';
import type { Project, Status } from '../../api/types';
import { useI18n } from '../../i18n';
import { useTakeover } from '../../logic/takeover';
import { useKit } from '../../parts/kit';
import './takeover.css';

/** In the settings. */
export function TakeoverSetting() {
  const { t } = useI18n();
  const { Button, Choice } = useKit();
  const { takeOver } = useTakeover();
  return (
    <Choice label={t('takeover.title')} hint={t('takeover.setting_hint')}>
      <Button icon={FolderGit2} onClick={() => takeOver()}>
        {t('takeover.choose')}
      </Button>
    </Choice>
  );
}

/** Instead of an empty list, when a folder was searched for repositories. */
export function TakeoverOffer({ folder }: { folder: string }) {
  const { t } = useI18n();
  const { Button } = useKit();
  const { takeOver } = useTakeover();
  return (
    <div className="takeover-hint" role="status">
      <p>{t('takeover.none_here')}</p>
      <Button icon={FolderGit2} onClick={() => takeOver(folder)}>
        {t('takeover.open')}
      </Button>
    </div>
  );
}

/** Above the changes, until there is a first commit. */
export function FirstCommitHint({ project, status }: { project: Project; status: Status }) {
  const { t } = useI18n();
  const { Button } = useKit();
  const { prepare } = useTakeover();
  if (status.head || status.operation) return null;
  return (
    <section className="takeover-hint">
      <p>{t('takeover.no_commit_yet')}</p>
      <Button onClick={() => prepare(project)}>{t('takeover.first')}</Button>
    </section>
  );
}
