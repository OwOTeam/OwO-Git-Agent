import { Play, RotateCcw, StepForward } from 'lucide-react';
import type { InterfaceId, Language, Theme } from '../../../api/types';
import { LANGUAGES, useI18n } from '../../../i18n';
import { useMotionIsOn } from '../../../lib/appearance';
import { lengthsOf, roughly, total } from '../../../lib/film';
import { BASIC } from '../../../logic/chapters';
import { useGuide } from '../../../logic/guide';
import { useShell } from '../../../logic/shell';
import { useKit } from '../../../parts/kit';

const INTERFACES: InterfaceId[] = ['glass', 'classic'];
const THEMES: Theme[] = ['system', 'light', 'dark'];

/** First how it looks and in which language, then one button. */
export function Hello({ onSkip }: { onSkip: () => void }) {
  const { t, language } = useI18n();
  const { settings, saveSettings } = useShell();
  const { stopped, watch } = useGuide();
  const { Button, Choice, Views, names } = useKit();
  const moving = useMotionIsOn();
  const time = roughly(total(lengthsOf(BASIC, language, t)), language);
  const goesOn = stopped && t('film.go_on', { chapter: t(`film.${stopped}`) });
  return (
    <div className="film-page film-hello">
      <Emblem />
      <div>
        <h2>{t('guide.welcome')}</h2>
        <p>{t('guide.welcome_text')}</p>
      </div>
      <div className="film-panel">
        <Choice label={t('settings.language')}>
          <select
            className={names.input}
            value={settings.language ?? language}
            aria-label={t('settings.language')}
            onChange={(event) => void saveSettings({ language: event.target.value as Language })}
          >
            {LANGUAGES.map(({ id, name }) => (
              <option key={id} value={id} lang={id}>
                {name}
              </option>
            ))}
          </select>
        </Choice>
        <Choice label={t('settings.theme')}>
          <Views
            label={t('settings.theme')}
            value={settings.theme}
            options={THEMES.map((id) => ({ id, label: t(`settings.theme_${id}`) }))}
            onChange={(id) => void saveSettings({ theme: id as Theme })}
          />
        </Choice>
        <Choice label={t('settings.interface')} hint={t('guide.interface_hint')}>
          <Views
            label={t('settings.interface')}
            value={settings.interface}
            options={INTERFACES.map((id) => ({ id, label: t(`settings.interface_${id}`) }))}
            onChange={(id) => void saveSettings({ interface: id as InterfaceId })}
          />
        </Choice>
      </div>
      <div className="film-choose">
        {goesOn ? (
          <>
            <Button kind="primary" icon={moving ? Play : StepForward} first onClick={() => watch({ goesOn: true })}>
              {goesOn}
            </Button>
            <Button icon={RotateCcw} onClick={() => watch()}>{t('film.from_start')}</Button>
          </>
        ) : (
          <>
            {moving && (
              <Button kind="primary" icon={Play} first onClick={() => watch()}>
                {t('film.watch', { time })}
              </Button>
            )}
            <Button kind={moving ? undefined : 'primary'} icon={StepForward} first={!moving} onClick={() => watch({ byHand: true })}>
              {t('film.by_hand')}
            </Button>
          </>
        )}
        <Button kind="quiet" onClick={onSkip}>
          {t('guide.skip')}
        </Button>
      </div>
      {!moving && <p className={names.muted}>{t('film.still_hint')}</p>}
    </div>
  );
}

/** A line of commits that branches, comes back together and ends in the program. */
function Emblem() {
  const delay = (ms: number) => ({ animationDelay: `${ms}ms` });
  return (
    <div className="film-emblem" aria-hidden>
      <svg viewBox="0 0 320 96">
        <path pathLength={1} d="M10 64H250" />
        <path pathLength={1} data-of="branch" d="M74 64c26 0 22-36 48-36h44c26 0 22 36 48 36" />
        {[10, 58, 106, 154, 214].map((x, at) => (
          <circle key={x} cx={x} cy={64} r={6} style={delay(120 + at * 170)} />
        ))}
        {[126, 162].map((x, at) => (
          <circle key={x} data-of="branch" cx={x} cy={28} r={6} style={delay(620 + at * 170)} />
        ))}
      </svg>
      <img src="/icon.svg" alt="" width={72} height={72} />
    </div>
  );
}
