import type { Plan } from '../../api/types';
import { useI18n } from '../../i18n';
import { reached } from '../../lib/reserve';
import { isTaskAgent, usePlans } from '../../logic/plans';
import { useReserveChange, useReserveWords } from '../../logic/reserve';
import { useKit } from '../../parts/kit';
import { Unfold } from '../../parts/Unfold';
import { ConnectHold } from '../follow/HookList';
import { ReserveButtons } from '../Reserve';

/** Saving the form changes the policy. Connecting a hook or lifting a stop takes effect at once. */
export function ReserveSettings({ plan, stop, setStop }: { plan: Plan; stop: boolean; setStop: (stop: boolean) => void }) {
  const { t } = useI18n();
  const { Button, Field, names } = useKit();
  // Keep the draft in the form while immediate decisions update underneath it.
  const current = usePlans().data?.find((item) => item.agent === plan.agent) ?? plan;
  const { busy, change } = useReserveChange(current);
  const { reset } = useReserveWords();
  const { agent, name, hold_connected, allowed_until } = current;
  if (!isTaskAgent(agent)) return <p className={names.muted}>{t('reserve.no_hook', { name })}</p>;
  return (
    <>
      <Field label={t('reserve.when')}>
        <select className={names.input} value={stop ? 'stop' : 'warn'} onChange={(event) => setStop(event.target.value === 'stop')}>
          <option value="stop">{t('reserve.stop')}</option>
          <option value="warn">{t('reserve.warn')}</option>
        </select>
      </Field>
      <Unfold>
        {stop && (
          <div className={names.row}>
            <span className={names.muted}>{t(hold_connected ? 'reserve.connected' : 'reserve.missing', { name })}</span>
            {!hold_connected && <ConnectHold agent={agent} />}
            {hold_connected && agent === 'codex' && <span className={names.muted}>{t('follow.codex_step')}</span>}
          </div>
        )}
      </Unfold>
      <Unfold>
        {allowed_until && (
          <div className={names.row}>
            <span>{t('reserve.allowed')} · {reset(allowed_until)}</span>
            <Button busy={busy} onClick={() => void change({ allow_until_reset: false })}>{t('reserve.revoke')}</Button>
          </div>
        )}
      </Unfold>
      <Unfold>
        {reached(current) && (
          <div className={names.row}>
            <span>{t('reserve.chat', { keep: current.reserve.keep })} · {reset(current.reserve.resets_at)}</span>
            <ReserveButtons plan={current} task />
          </div>
        )}
      </Unfold>
    </>
  );
}
