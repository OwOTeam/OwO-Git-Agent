import { FolderPlus, LoaderCircle } from 'lucide-react';
import { useI18n } from '../i18n';
import { useDrop } from '../logic/drop';
import type { Workspace } from '../logic/Root';
import { useTakeover } from '../logic/takeover';

/** Covers the window while something is held over it. */
export function DropArea({ workspace }: { workspace: Workspace }) {
  const { t } = useI18n();
  const { takeOver } = useTakeover();
  const { over, busy } = useDrop({
    projects: workspace.projects,
    onShow: workspace.select,
    onAdded: workspace.refresh,
    onEnter: () => workspace.setDialog('add'),
    onTakeOver: takeOver,
  });
  return (
    <div className="drop-area" data-on={over || busy || undefined} role="status">
      {(over || busy) && (
        <div className="drop-area__card">
          {over ? <FolderPlus size={28} aria-hidden /> : <LoaderCircle size={28} className="spin" aria-hidden />}
          <strong>{t(over ? 'drop.title' : 'drop.searching')}</strong>
          {over && <span>{t('drop.text')}</span>}
        </div>
      )}
    </div>
  );
}
