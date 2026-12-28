import { Check, History } from 'lucide-react';
import { CodeText } from '../code';
import { useI18n } from '../../i18n';
import type { DesksState } from '../../logic/desks';
import type { DeskWords } from '../../logic/deskWords';
import { pending, period } from '../../lib/reserve';
import { usePlans } from '../../logic/plans';
import { useReserveWords } from '../../logic/reserve';
import { useKit } from '../../parts/kit';
import { ReserveButtons } from '../Reserve';
import { AnsweredButton } from './Answered';

/** On top of everything: only what nobody else can do, with the same numbers as at the desks. */
export function Needs({ state, words, hasDesks }: { state: DesksState; words: DeskWords; hasDesks: boolean }) {
  const { t } = useI18n();
  const { Button } = useKit();
  const { needs, at, replay, open, reading } = state;
  const reserves = usePlans().data?.filter(pending) ?? [];
  const { title, reset } = useReserveWords();
  if (!hasDesks && !reading && !reserves.length) return null;
  if (replay.at !== null) {
    return (
      <section className="desk-needs" data-quiet aria-label={t('desks.needs')}>
        <p>
          <History size={16} aria-hidden />
          <span>{t('desks.past', { time: words.time(at) })}</span>
        </p>
        <Button onClick={replay.toNow}>{t('desks.to_now')}</Button>
      </section>
    );
  }
  if (!needs.length && !reading && !reserves.length) {
    return (
      <section className="desk-needs" data-quiet aria-label={t('desks.needs')}>
        <p>
          <Check size={16} aria-hidden />
          <span>{t('desks.needs_none')}</span>
        </p>
      </section>
    );
  }
  return (
    <section className="desk-needs" aria-label={t('desks.needs')}>
      <h2>{t('desks.needs')}</h2>
      <ol>
        {needs.map((need, at) => (
          <li key={`${need.who} ${need.why} ${need.from}`}>
            <b className="desk-number">{at + 1}</b>
            <p>
              <b>{words.nameOf(need.who)}</b> <span data-copyable><CodeText text={words.need(need)} /></span>{' '}
              <small>{t('desks.waits', { time: words.minutes(state.now - need.from) })}</small>
              {need.why === 'unanswered' && <span className="desk-needs__hint">{t('desks.answered_hint')}</span>}
            </p>
            {need.why === 'unanswered' && <AnsweredButton state={state} who={need.who} since={need.from} />}
            <Button kind={at === 0 ? 'primary' : undefined} label={t('desks.look_at', { name: words.nameOf(need.who) })} onClick={() => open(need.who)}>
              {t('desks.look')}
            </Button>
          </li>
        ))}
        {reading?.map((read, at) => (
          <li key={read.id}>
            <b className="desk-number">{needs.length + at + 1}</b>
            <p>{read.title} {read.subject && <bdi data-copyable>{read.subject}</bdi>}</p>
            <Button kind={!needs.length && at === 0 ? 'primary' : undefined} onClick={read.open}>{t('desks.look')}</Button>
          </li>
        ))}
        {reserves.map((plan, index) => (
          <li key={period(plan)}>
            <b className="desk-number">{needs.length + (reading?.length ?? 0) + index + 1}</b>
            <p>{title(plan)} <small>{reset(plan.reserve.resets_at)}</small></p>
            <ReserveButtons plan={plan} />
          </li>
        ))}
      </ol>
    </section>
  );
}
