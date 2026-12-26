import { Plug } from 'lucide-react';
import type { Project } from '../../api/types';
import { useI18n } from '../../i18n';
import { useFollow } from '../../logic/follow';
import { useShell } from '../../logic/shell';
import { useKit } from '../../parts/kit';
import { Tick } from '../../parts/Tick';

/** Whether what agents outside do in this project is known at once. */
export function ProjectFollow({ project, isFollowed, onDone }: { project: Project; isFollowed: boolean; onDone: () => Promise<unknown> }) {
  const { t } = useI18n();
  const { Button, Choice, names } = useKit();
  const { openSettings } = useShell();
  const { data, busy, isConnected, follow } = useFollow();
  const isAlone = isFollowed && data !== undefined && !isConnected;
  const hint = !isFollowed ? 'follow.project_off' : isAlone ? 'follow.project_unconnected' : 'follow.project_on';
  const set = async (on: boolean) => {
    if (await follow(project.id, on)) await onDone();
  };
  return (
    <div className="desks__follow">
      <Choice label={t('follow.project')} hint={t(hint)}>
        <Tick type="checkbox" role="switch" className="switch" aria-label={t('follow.project')} checked={isFollowed} busy={busy !== null} onChange={(event) => void set(event.target.checked)} />
      </Choice>
      {isAlone && (
        <div className={names.row}>
          <Button icon={Plug} onClick={() => openSettings('models')}>
            {t('follow.to_settings')}
          </Button>
        </div>
      )}
    </div>
  );
}
