import { Bot } from 'lucide-react';
import type { Visit } from '../../api/visits';
import { useI18n } from '../../i18n';
import { useVisits, useVisitWords } from '../../logic/visits';
import { useKit } from '../../parts/kit';
import './visits.css';

/** Which agents outside of this program used it, and for what. */
export function VisitsWindow({ onClose }: { onClose: () => void }) {
  const { t } = useI18n();
  const { Empty, Loading, Problem, Window, names } = useKit();
  const { data, error, reload } = useVisits();
  return (
    <Window title={t('visits.title')} onClose={onClose}>
      {error && !data && <Problem error={error} onRetry={reload} />}
      {!data && !error && <Loading />}
      {data && (
        <>
          <PauseSwitch />
          {data.visits.length === 0 ? (
            <Empty icon={Bot} title={t('visits.none')}>
              <p className={names.muted}>{t('visits.none_hint')}</p>
            </Empty>
          ) : (
            <ul className="visits" aria-label={t('visits.title')}>
              {data.visits.map((visit) => (
                <Line key={visit.id} visit={visit} />
              ))}
            </ul>
          )}
          <p className={names.muted}>{t('visits.scope')}</p>
        </>
      )}
    </Window>
  );
}

/** Stops all of them at once. The service refuses, not this window. */
export function PauseSwitch() {
  const { t } = useI18n();
  const { Choice } = useKit();
  const { data, busy, change } = useVisits();
  const paused = data?.paused ?? false;
  return (
    <Choice label={t('visits.pause')} hint={t(paused ? 'visits.paused_hint' : 'visits.pause_hint')}>
      <input
        type="checkbox"
        role="switch"
        className="switch"
        aria-label={t('visits.pause')}
        checked={paused}
        disabled={busy || !data}
        onChange={(event) => void change({ paused: event.target.checked })}
      />
    </Choice>
  );
}

function Line({ visit }: { visit: Visit }) {
  const { t, ago, dateTime, number } = useI18n();
  const { Tag, names } = useKit();
  const { name, did, why } = useVisitWords();
  const { count, failed, first, last } = visit;
  const more = [did(visit), count > 1 && t('visits.times', { count: number(count) }), why(visit)];
  return (
    <li>
      <span className="visits__text">
        <strong>{name(visit)}</strong>
        <span className={names.muted}>{more.filter(Boolean).join(' · ')}</span>
      </span>
      <span className="visits__side">
        {visit.refused ? (
          <Tag tone="over">{t('visits.refused')}</Tag>
        ) : failed > 0 ? (
          <Tag tone="warning">{t('visits.failed', { count: failed })}</Tag>
        ) : (
          visit.now && <Tag tone="active" icon={Bot}>{t('visits.now')}</Tag>
        )}
        <time className={names.muted} dateTime={last} title={[...new Set([first, last].map(dateTime))].join(' – ')}>
          {ago(last)}
        </time>
      </span>
    </li>
  );
}
