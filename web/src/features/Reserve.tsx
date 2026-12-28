import type { Notice } from '../lib/notices';
import { answerTo, pending, type ReachedPlan } from '../lib/reserve';
import { useI18n } from '../i18n';
import { usePlans } from '../logic/plans';
import { useReserveChange, useReserveWords } from '../logic/reserve';
import { useKit } from '../parts/kit';

export function ReserveButtons({ plan, task }: { plan: ReachedPlan; task?: boolean }) {
  const { t } = useI18n();
  const { Button } = useKit();
  const { busy, change } = useReserveChange(plan);
  return (
    <>
      <Button busy={busy} onClick={() => void change(answerTo(plan, true))}>{t('reserve.allow')}</Button>
      {!task && <Button busy={busy} onClick={() => void change(answerTo(plan, false))}>{t('reserve.ok')}</Button>}
    </>
  );
}

export function ReserveNotice({ reserve }: { reserve: NonNullable<Notice['reserve']> }) {
  const { names } = useKit();
  const plan = usePlans().data?.filter(pending).find((item) => item.agent === reserve.agent && item.reserve.resets_at === reserve.reset);
  return plan && <div className={names.row}><ReserveButtons plan={plan} /></div>;
}

export function TaskReserve({ plan }: { plan: ReachedPlan }) {
  const { t } = useI18n();
  const { Note, names } = useKit();
  const { reset } = useReserveWords();
  return (
    <Note>
      <span className={names.row}>
        <span>{t('error.agent_reserve_reached')} {reset(plan.reserve.resets_at)}</span>
        <ReserveButtons plan={plan} task />
      </span>
    </Note>
  );
}
