import { useI18n } from '../../i18n';
import { MOST_PLACES, useQueue } from '../../logic/queue';
import { useTools } from '../../logic/tools';
import { useKit } from '../../parts/kit';
import { QueuePrefix } from './QueuePrefix';
import './queue.css';

/** How heavy work waits: how much at once, and how a command gets into the line. */
export function QueueSettings() {
  const { t } = useI18n();
  const { Button, Card, Choice, Problem, names } = useKit();
  const { open } = useTools();
  const { view, busy, allow } = useQueue();
  if (view.error && !view.data) {
    return (
      <Card title={t('queue.settings')}>
        <Problem error={view.error} onRetry={view.reload} />
      </Card>
    );
  }
  return (
    <Card title={t('queue.settings')}>
      <Choice label={t('queue.places')} hint={t('queue.places_hint')}>
        <select
          className={names.input}
          aria-label={t('queue.places')}
          value={view.data?.places ?? 1}
          disabled={!view.data || busy === 'places'}
          onChange={(event) => void allow(Number(event.target.value))}
        >
          {Array.from({ length: MOST_PLACES }, (_, at) => at + 1).map((places) => (
            <option key={places} value={places}>
              {places}
            </option>
          ))}
        </select>
      </Choice>
      <Choice label={t('queue.use')} hint={t('queue.none_text')}>
        <Button onClick={() => open({ kind: 'queue' })}>{t('queue.open')}</Button>
      </Choice>
      <QueuePrefix />
    </Card>
  );
}
