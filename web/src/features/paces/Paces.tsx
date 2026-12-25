import { ChevronDown, ChevronUp, Gauge } from 'lucide-react';
import { useLayoutEffect, useRef } from 'react';
import { useI18n } from '../../i18n';
import { URGENCY, usedOf, type PacePlace } from '../../lib/pace';
import { usePaces, usePaceWords, useSpoken, type PaceWords } from '../../logic/pace';
import { planName, useRefreshPlans } from '../../logic/plans';
import { useKit } from '../../parts/kit';
import { PaceCard, PaceTag } from './PaceCard';
import './paces.css';

/**
 * Whether the subscriptions last until they come back. One line as long as all
 * is well; it opens by itself when it gets tight.
 */
export function Paces() {
  const { t } = useI18n();
  const state = usePaces();
  const words = usePaceWords();
  const { places, worst, isOpen, toggle } = state;
  const spoken = useSpoken(places, (window, plan) => `${planName(plan)}: ${words.says(window.pace).replaceAll('**', '')}`);
  const section = useRef<HTMLElement>(null);
  const byHand = useRef(false);
  // The button that was used goes away. The other one takes its place.
  useLayoutEffect(() => {
    if (byHand.current) section.current?.querySelector<HTMLElement>('[data-fold]:not([inert] *)')?.focus();
    byHand.current = false;
  }, [isOpen]);
  if (!places.length) return <Unknown state={state} />;
  const fold = () => {
    byHand.current = true;
    toggle();
  };
  return (
    <section className="paces" ref={section} aria-label={t('pace.title')} data-open={isOpen || undefined} data-worst={worst || undefined}>
      <div className="paces__part" inert={isOpen}>
        <button type="button" className="pace-line" data-fold aria-expanded={false} onClick={fold}>
          <Gauge size={18} aria-hidden />
          <span className="pace-line__all">
            {places.map((place) => <Brief key={place.plan.agent} place={place} words={words} />)}
          </span>
          <ChevronDown size={18} aria-hidden />
        </button>
      </div>
      <div className="paces__part" inert={!isOpen}>
        <div className="paces__cards">
          <button type="button" className="paces__fold" data-fold aria-expanded aria-label={t('pace.close')} title={t('pace.close')} onClick={fold}>
            <ChevronUp size={18} aria-hidden />
          </button>
          {places.map((place) => (
            <div className="paces__place" key={place.plan.agent} data-main={(worst > 0 && place.plan.watched && URGENCY[place.first.pace.mood] === worst) || undefined}>
              <PaceCard place={place} words={words} isLoud={state.isLoud(place)} onHush={() => state.hush(place)} onShowUse={state.showUse} />
            </div>
          ))}
        </div>
      </div>
      <p className="visually-hidden sr" role="status">{spoken}</p>
    </section>
  );
}

/** What the line says about one account: `17:30: about 74%`, or when nothing is left. */
function useAhead(words: PaceWords) {
  const { t } = useI18n();
  return ({ first: { pace } }: PacePlace) => {
    if (pace.runs_out_at !== null) return t('pace.out_at', { time: words.when(pace.runs_out_at) });
    if (pace.mood === 'empty' && pace.resets_at !== null) return t('pace.back_at', { time: words.when(pace.resets_at) });
    if (pace.at_reset && pace.resets_at !== null) return t('pace.then', { time: words.when(pace.resets_at), share: words.share(pace) });
    return '';
  };
}

function Brief({ place, words }: { place: PacePlace; words: PaceWords }) {
  const { t } = useI18n();
  const ahead = useAhead(words)(place);
  const { plan, first } = place;
  return (
    <span className="pace-brief">
      <strong>{planName(plan)}</strong>
      <span>{t('pace.brief', { name: words.nameOf(first), used: usedOf(first) })}</span>
      {ahead && <span>{ahead}</span>}
      <PaceTag pace={first.pace} />
    </span>
  );
}

/** Nobody has asked yet, or there was no answer. Without a subscription there is nothing to say. */
function Unknown({ state: { plans } }: { state: ReturnType<typeof usePaces> }) {
  const { t } = useI18n();
  const { Button } = useKit();
  const { refresh, busy } = useRefreshPlans();
  const isNew = plans?.every((plan) => plan.checked_at === null && !plan.error) && plans.some((plan) => plan.installed);
  const failed = plans?.filter((plan) => plan.error).map(planName) ?? [];
  if (!plans || (!isNew && !failed.length)) return null;
  return (
    <section className="paces paces--unknown" aria-label={t('pace.title')}>
      <Gauge size={18} aria-hidden />
      <p>{failed.length ? t('pace.failed', { name: failed.join(', ') }) : t('pace.unknown')}</p>
      <Button busy={busy} onClick={() => void refresh()}>{t(failed.length ? 'common.retry' : 'pace.ask')}</Button>
    </section>
  );
}
