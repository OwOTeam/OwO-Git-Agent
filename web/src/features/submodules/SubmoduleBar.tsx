import { Boxes } from 'lucide-react';
import type { Project, Status } from '../../api/types';
import { useI18n } from '../../i18n';
import { useSubmoduleBar } from '../../logic/submodules';
import { useTools } from '../../logic/tools';
import { useKit } from '../../parts/kit';
import './submodules.css';

/** After a pull or a switch: which submodules have to follow. Nothing is contacted by itself. */
export function SubmoduleBar({ project, status }: { project: Project; status: Status | undefined }) {
  const { t } = useI18n();
  const { Button } = useKit();
  const { missing, moved, hidden, update, later } = useSubmoduleBar(project, status);
  if (hidden) return null;
  return (
    <section className="submodule-bar" role="status">
      <Boxes size={18} aria-hidden />
      <p>
        {missing > 0 && <span>{t('submodules.bar_missing', { count: missing })}</span>}
        {moved > 0 && <span>{t('submodules.bar_moved', { count: moved })}</span>}
      </p>
      <Button onClick={update}>{t(moved ? 'submodules.bar_update' : 'submodules.bar_download')}</Button>
      <Button kind="quiet" onClick={later}>
        {t('submodules.later')}
      </Button>
    </section>
  );
}

/** Next to the name of a project that has submodules. */
export function SubmoduleMark({ project, status }: { project: Project; status: Status | undefined }) {
  const { t } = useI18n();
  const { IconButton } = useKit();
  const tools = useTools();
  if (!status?.submodules) return null;
  return <IconButton icon={Boxes} label={t('submodules.mark')} onClick={() => tools.open({ kind: 'submodules', project })} />;
}
