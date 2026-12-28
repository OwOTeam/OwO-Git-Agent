import { ChevronDown, ChevronUp, Gauge, RefreshCw } from 'lucide-react';
import { useLayoutEffect, useRef, type Ref } from 'react';
import type { Plan } from '../../api/types';
import { useI18n } from '../../i18n';
import { isOver, URGENCY, usedOf, type PacePlace } from '../../lib/pace';
import { clock, usePaces, usePaceWords, useSpoken, type PacesState, type PaceWords } from '../../logic/pace';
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
  // Asked before the page changes: what closes or goes away takes the keyboard with it.
  const wasInside = section.current?.contains(document.activeElement) ?? false;
  // Then the button that opens or closes takes over. It also does so for the other one, which was just used.
  useLayoutEffect(() => {
    const now = document.activeElement;
    const isLost = wasInside && !(section.current?.contains(now) && !now?.closest('[inert]'));
    if (byHand.current || isLost) section.current?.querySelector<HTMLElement>('[data-fold]:not([inert] *)')?.focus();
    byHand.current = false;
  });
  if (!places.length) return <Unknown state={state} ref={section} />;
  const fold = () => {
    byHand.current = true;
    toggle();
  };
  return (
    <section className="paces" ref={section} aria-label={t('pace.title')} data-open={isOpen || undefined} data-worst={worst || undefined} data-many={places.length > 2 || undefined}>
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
              <PaceCard place={place} words={words} unseen={state.unseen(place)} onHush={state.hush} onShowUse={state.showUse} />
            </div>
          ))}
        </div>
      </div>
      <Unread plans={state.plans} />
      <p className="visually-hidden sr" role="status">{spoken}</p>
    </section>
  );
}

/** What the line says about one account: `about 74% at 17:30`, or when nothing is left. */
function useAhead(words: PaceWords) {
  const { t } = useI18n();
  return ({ first: { pace } }: PacePlace) => {
    if (isOver(pace, clock())) return t('pace.over');
    if (pace.runs_out_at !== null) return t('pace.out_at', { time: words.when(pace.runs_out_at) });
    if (pace.mood === 'empty' && pace.resets_at !== null) return t('pace.back_at', { time: words.when(pace.resets_at) });
    if (pace.at_reset && pace.resets_at !== null) return t('pace.then', { time: words.at(pace.resets_at), share: words.share(pace) });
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
function Unknown({ state: { plans }, ref }: { state: PacesState; ref: Ref<HTMLElement> }) {
  const { t } = useI18n();
  const isNew = plans?.every((plan) => plan.checked_at === null && !plan.error) && plans.some((plan) => plan.installed);
  if (!isNew && !unreadOf(plans).length) return null;
  return (
    <section className="paces" ref={ref} aria-label={t('pace.title')}>
      {isNew ? <Ask text={t('pace.unknown')} button={t('pace.ask')} /> : <Unread plans={plans} />}
    </section>
  );
}

/** Accounts that did not answer, and of which nothing is known from before. */
const unreadOf = (plans: Plan[] | undefined) => (plans ?? []).filter((plan) => plan.error && !plan.windows.length);

/** The others can be read all the same, so it says which one is missing. */
function Unread({ plans }: { plans: Plan[] | undefined }) {
  const { t } = useI18n();
  const names = unreadOf(plans).map(planName);
  return names.length > 0 && <Ask text={t('pace.failed', { name: names.join(', ') })} button={t('common.try_again')} />;
}

function Ask({ text, button }: { text: string; button: string }) {
  const { Button } = useKit();
  const { refresh, busy } = useRefreshPlans();
  return (
    <div className="pace-ask">
      <Gauge size={18} aria-hidden />
      <p>{text}</p>
      <Button icon={RefreshCw} busy={busy} onClick={() => void refresh()}>{button}</Button>
    </div>
  );
}
