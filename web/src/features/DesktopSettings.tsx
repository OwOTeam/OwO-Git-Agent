import type { Settings } from '../api/types';
import { useI18n } from '../i18n';
import { desktop } from '../lib/desktop';
import { useShell } from '../logic/shell';
import { useKit } from '../parts/kit';

const NEWS = ['notify_commits', 'notify_ci', 'notify_done'] as const satisfies (keyof Settings)[];

/** What only the desktop window can do. In a browser there is nothing to set. */
export function DesktopSettings() {
  const { t } = useI18n();
  const { settings, saveSettings } = useShell();
  const { Card, Choice, names } = useKit();
  if (!desktop) return null;
  const { keep_in_tray: keep } = settings;
  return (
    <Card title={t('desktop.settings')}>
      <Choice label={t('desktop.closing')} hint={t('desktop.closing_hint')}>
        <select
          className={names.input}
          aria-label={t('desktop.closing')}
          value={keep === null ? 'ask' : keep ? 'tray' : 'quit'}
          onChange={({ target }) =>
            void saveSettings({ keep_in_tray: target.value === 'ask' ? null : target.value === 'tray' })
          }
        >
          <option value="ask">{t('desktop.ask')}</option>
          <option value="tray">{t('desktop.keep')}</option>
          <option value="quit">{t('desktop.quit')}</option>
        </select>
      </Choice>
      <p className={names.muted}>{t('desktop.news')}</p>
      {NEWS.map((name) => (
        <Choice key={name} label={t(`desktop.${name}`)}>
          <input
            type="checkbox"
            role="switch"
            className="switch"
            aria-label={t(`desktop.${name}`)}
            checked={settings[name]}
            onChange={(event) => void saveSettings({ [name]: event.target.checked })}
          />
        </Choice>
      ))}
    </Card>
  );
}
