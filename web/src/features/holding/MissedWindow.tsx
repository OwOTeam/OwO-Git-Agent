import type { Missed } from '../../api/follow';
import { useI18n } from '../../i18n';
import { AGENT_NAMES } from '../../logic/agents';
import { useSeen } from '../../logic/holding';
import { useKit } from '../../parts/kit';
import '../visits/visits.css';

/** Nobody reads more than this. */
const MOST = 50;

/** What agents have changed with Git while nobody could be asked. It is said once. */
export function MissedWindow({ all, onClose }: { all: Missed[]; onClose: () => void }) {
  const { t, ago, dateTime, number } = useI18n();
  const { Button, Note, Window, names } = useKit();
  const { busy, see } = useSeen(all, onClose);
  const lines = all.filter((missed) => !missed.full);
  const more = lines.length - MOST;
  return (
    <Window
      title={t('missed.title')}
      stays
      onClose={() => void see()}
      footer={
        <Button kind="primary" busy={busy} onClick={() => void see()} first>
          {t('missed.close')}
        </Button>
      }
    >
      <p>{t('missed.text')}</p>
      {lines.length < all.length && <Note>{t('missed.full')}</Note>}
      <ul className="visits" aria-label={t('missed.title')}>
        {lines.slice(0, MOST).map((missed, index) => (
          <li key={index}>
            <span className="visits__text">
              <strong>{missed.project_name ?? t('missed.somewhere')}</strong>
              <span className={names.muted}>
                {[AGENT_NAMES[missed.agent], ...missed.operations.map((operation) => t(`operation_kind.${operation}`))].join(' · ')}
              </span>
            </span>
            <span className="visits__side">
              <time className={names.muted} dateTime={missed.at} title={dateTime(missed.at)}>
                {ago(missed.at)}
              </time>
            </span>
          </li>
        ))}
      </ul>
      {more > 0 && <p className={names.muted}>{t('missed.more', { count: more, number: number(more) })}</p>}
      <p className={names.muted}>{t('missed.hint')}</p>
    </Window>
  );
}
