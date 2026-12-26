import { Plug } from 'lucide-react';
import type { Project } from '../../api/types';
import { useI18n } from '../../i18n';
import { useHolding } from '../../logic/holding';
import { useShell } from '../../logic/shell';
import { useFamily } from '../../logic/trees';
import { useKit } from '../../parts/kit';
import { Tick } from '../../parts/Tick';

/** Whether agents outside wait for the user before they change this project with Git. */
export function ProjectHold({ project: shown }: { project: Project }) {
  const { t } = useI18n();
  const { Button, Choice, names } = useKit();
  const { openSettings } = useShell();
  // All folders of a project have one switch.
  const project = useFamily().home(shown);
  const { data, busy, isConnected, isHeld, hold } = useHolding();
  const isOn = isHeld(project.id);
  const isAlone = isOn && !isConnected;
  const hint = !isOn ? 'hold.project_off' : isAlone ? 'hold.project_unconnected' : 'hold.project_on';
  return (
    <div className="desks__follow">
      <Choice label={t('hold.project')} hint={t(hint)}>
        <Tick
          type="checkbox"
          role="switch"
          className="switch"
          aria-label={t('hold.project')}
          checked={isOn}
          busy={busy !== null}
          disabled={!data}
          onChange={(event) => void hold(project, event.target.checked)}
        />
      </Choice>
      {isAlone && (
        <div className={names.row}>
          <Button icon={Plug} onClick={() => openSettings('models')}>
            {t('hold.to_settings')}
          </Button>
        </div>
      )}
    </div>
  );
}
