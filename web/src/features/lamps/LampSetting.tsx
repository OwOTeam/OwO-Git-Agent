import { useI18n } from '../../i18n';
import { useLampSwitch } from '../../logic/lamps';
import { useKit } from '../../parts/kit';
import { Tick } from '../../parts/Tick';

/** Turns off only the blinking. The lamps stay. */
export function LampSetting() {
  const { t } = useI18n();
  const { Choice } = useKit();
  const { on, isUseless, change } = useLampSwitch();
  return (
    <Choice label={t('lamps.setting')} hint={t(isUseless ? 'lamps.setting_still' : 'lamps.setting_hint')}>
      <Tick
        type="checkbox"
        role="switch"
        className="switch"
        aria-label={t('lamps.setting')}
        checked={on && !isUseless}
        disabled={isUseless}
        onChange={(event) => change(event.target.checked)}
      />
    </Choice>
  );
}
