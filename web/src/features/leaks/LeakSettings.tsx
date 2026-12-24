import { useI18n } from '../../i18n';
import { useCheckAll } from '../../logic/leaks';
import { useShell } from '../../logic/shell';
import { useKit } from '../../parts/kit';

const SWITCHES = ['check_history', 'notify_leaks'] as const;

/** Looking for secrets in what is already committed, for all projects. */
export function LeakSettings() {
  const { t } = useI18n();
  const { settings, saveSettings } = useShell();
  const { Button, Card, Choice } = useKit();
  const all = useCheckAll();
  return (
    <Card title={t('leaks.title')}>
      {SWITCHES.map((name) => (
        <Choice key={name} label={t(`leaks.${name}`)} hint={t(`leaks.${name}_hint`)}>
          <input
            type="checkbox"
            role="switch"
            className="switch"
            aria-label={t(`leaks.${name}`)}
            checked={settings[name]}
            onChange={(event) => void saveSettings({ [name]: event.target.checked })}
          />
        </Choice>
      ))}
      <Choice label={t('leaks.all')} hint={t('leaks.all_hint')}>
        <Button busy={all.busy} onClick={() => void all.start()}>
          {t('leaks.all_start')}
        </Button>
      </Choice>
    </Card>
  );
}
