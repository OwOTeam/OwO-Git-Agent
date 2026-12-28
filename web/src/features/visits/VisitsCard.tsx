import { List } from 'lucide-react';
import { useI18n } from '../../i18n';
import { useTools } from '../../logic/tools';
import { useVisits } from '../../logic/visits';
import { useKit } from '../../parts/kit';
import { Tick } from '../../parts/Tick';
import { PauseSwitch } from './VisitsWindow';

/** In the settings: agents outside of this program. */
export function VisitsCard() {
  const { t } = useI18n();
  const { Button, Card, Choice, names } = useKit();
  const { open } = useTools();
  const { data, busy, change } = useVisits();
  return (
    <Card title={t('visits.card')}>
      <Choice label={t('visits.show')} hint={t('visits.show_hint')}>
        <Tick
          type="checkbox"
          role="switch"
          className="switch"
          aria-label={t('visits.show')}
          checked={data?.shown ?? true}
          busy={busy}
          disabled={!data}
          onChange={(event) => void change({ shown: event.target.checked })}
        />
      </Choice>
      <PauseSwitch />
      <div className={names.row}>
        <Button icon={List} onClick={() => open({ kind: 'visits' })}>{t('visits.open')}</Button>
      </div>
    </Card>
  );
}
