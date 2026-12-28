import { useSyncExternalStore } from 'react';
import { useI18n } from '../../i18n';
import { glassIsOff, glassTint, onAppearance, tintGlass } from '../../lib/appearance';
import { useKit } from '../../parts/kit';

/** From clear to tinted. It counts for this computer only, and nothing is sent. */
export function GlassSetting() {
  const { t } = useI18n();
  const { Choice } = useKit();
  const tint = useSyncExternalStore(onAppearance, glassTint);
  const off = useSyncExternalStore(onAppearance, glassIsOff);
  return (
    <Choice label={t('settings.glass')} hint={off ? t(`settings.glass_off_${off}`) : undefined}>
      <span className="glass-tint">
        <span aria-hidden>{t('settings.glass_clear')}</span>
        <input
          type="range"
          min={0}
          max={100}
          step={5}
          value={tint}
          disabled={off !== null}
          aria-label={t('settings.glass')}
          aria-valuetext={t('settings.glass_value', { percent: tint })}
          onChange={(event) => tintGlass(event.target.valueAsNumber)}
        />
        <span aria-hidden>{t('settings.glass_tinted')}</span>
      </span>
    </Choice>
  );
}
