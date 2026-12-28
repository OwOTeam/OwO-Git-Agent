import { ChartNoAxesColumn, ChevronDown, ChevronUp, Gauge, RefreshCw, TriangleAlert } from 'lucide-react';
import { useLayoutEffect, useRef, useState } from 'react';
import type { PlanWindow } from '../../api/types';
import { useI18n } from '../../i18n';
import { alarmsOf, countdown, isOver, levelsOf, pressuresOf, shownOf, URGENCY, windowKey, type PacePlace, type Pick } from '../../lib/pace';
import { useMedia } from '../../lib/useMedia';
import { clock, usePaces, usePaceWords, useSpoken, type PacesState, type PaceWords } from '../../logic/pace';
import { planName, useRefreshPlans, windowGroups } from '../../logic/plans';
import { useKit } from '../../parts/kit';
import { PaceTag } from '../paces/PaceCard';
import { PaceChart, useSecondsUntil } from '../paces/PaceChart';
import { sharesOf } from './quota';
import '../paces/paces.css';
import './deskPaces.css';

/** A narrow desk always starts on the summary. Its choice must not affect
 * the automatic alarm or the user's open/closed state on the wide page. */
export function DeskPaces({ narrow }: { narrow: boolean }) {
  const { t } = useI18n();
  const state = usePaces();
  const { places, plans, worst } = state;
  const words = usePaceWords();
  const spoken = useSpoken(places, (window, plan) => `${planName(plan)}: ${words.says(window.pace).replaceAll('**', '')}`);
  const compact = useMedia('(max-width: 900px)') || narrow;
  const [expanded, expand] = useState(false);
  const open = compact ? expanded : state.isOpen;
  const section = useRef<HTMLElement>(null);
  const byHand = useRef(false);
  const wasInside = section.current?.contains(document.activeElement);
  useLayoutEffect(() => {
    if (!compact) expand(false);
  }, [compact]);
  useLayoutEffect(() => {
    const now = document.activeElement;
    if (byHand.current || (wasInside && (!section.current?.contains(now) || now?.closest('[inert]')))) {
      section.current?.querySelector<HTMLElement>('[data-fold]:not([inert] *)')?.focus();
    }
    byHand.current = false;
  });
  const fold = () => {
    byHand.current = true;
    if (compact) expand(!open);
    else state.toggle();
  };
  const unread = (plans ?? []).filter((plan) => plan.error && !plan.windows.length).map(planName);
  const ask = !places.length && plans?.every((plan) => !plan.checked_at && !plan.error) && plans.some((plan) => plan.installed);
  if (!places.length && !ask && !unread.length) return null;
  return (
    <section
      className="paces desk-paces"
      ref={section}
      aria-label={t('pace.title')}
      data-compact={compact || undefined}
      data-open={open || undefined}
      data-worst={(!compact && worst) || undefined}
      data-many={places.length > 2 || undefined}
    >
      {places.length > 0 && (
        <>
          <div className="paces__part" inert={open}>
            <button type="button" className="pace-line" data-fold aria-expanded={false} onClick={fold}>
              <Gauge size={18} aria-hidden />
              <span className="pace-line__all">
                {places.map((place) => <Summary key={place.plan.agent} place={place} words={words} compact={compact} />)}
              </span>
              <ChevronDown size={18} aria-hidden />
            </button>
          </div>
          <div className="paces__part" inert={!open}>
            <div className="paces__cards">
              {places.map((place) => (
                <div className="paces__place" key={place.plan.agent} data-main={(worst > 0 && place.plan.watched && URGENCY[place.first.pace.mood] === worst) || undefined}>
                  <button type="button" className="paces__fold" data-fold aria-expanded aria-label={t('pace.collapse')} title={t('pace.collapse')} onClick={fold}>
                    <ChevronUp size={18} aria-hidden />
                  </button>
                  <Forecast place={place} words={words} state={state} />
                </div>
              ))}
            </div>
          </div>
        </>
      )}
      {(ask || unread.length > 0) && <ReadPlans missing={unread} />}
      <p className="visually-hidden sr" role="status">{spoken}</p>
    </section>
  );
}

function ReadPlans({ missing }: { missing: string[] }) {
  const { t } = useI18n();
  const { Button } = useKit();
  const { refresh, busy } = useRefreshPlans();
  return (
    <div className="pace-ask">
      <Gauge size={18} aria-hidden />
      <p>{missing.length ? t('pace.failed', { name: missing.join(', ') }) : t('pace.unknown')}</p>
      <Button icon={RefreshCw} busy={busy} onClick={() => void refresh()}>{t(missing.length ? 'common.try_again' : 'pace.ask')}</Button>
    </div>
  );
}

function Summary({ place: { plan, first }, words, compact }: { place: PacePlace; words: PaceWords; compact: boolean }) {
  const { t } = useI18n();
  const { left, pace } = first;
  const name = words.nameOf(first);
  const ahead = () => {
    if (isOver(pace, clock())) return t('pace.over');
    if (pace.runs_out_at !== null) return t('pace.out_at', { time: words.when(pace.runs_out_at) });
    if (pace.resets_at === null) return '';
    if (pace.mood === 'empty') return t('pace.back_at', { time: words.when(pace.resets_at) });
    return pace.at_reset ? t('pace.used_at_reset', { time: words.at(pace.resets_at), share: words.share(pace) }) : '';
  };
  return (
    <span className="pace-brief" title={compact ? [name, t(`pace.mood_${pace.mood}`)].join(' · ') : undefined}>
      <strong>{planName(plan)}</strong>
      {compact && plan.watched && URGENCY[pace.mood] > 0 && <TriangleAlert size={16} aria-label={t(`pace.mood_${pace.mood}`)} />}
      <span>{t(compact || !name ? 'plan.left' : 'plan.left_in', { name, left })}</span>
      {!compact && <><span>{ahead()}</span><PaceTag pace={pace} /></>}
    </span>
  );
}

/** The chart still measures cumulative use. Only the headline measures the
 * balance, with the same window and reading as the detailed usage page. */
function Forecast({ place, words, state }: { place: PacePlace; words: PaceWords; state: PacesState }) {
  const { t } = useI18n();
  const { Button, Views } = useKit();
  const [pick, choose] = useState<Pick | null>(null);
  const actions = useRef<HTMLDivElement>(null);
  const { plan, windows } = place;
  const unseen = state.unseen(place);
  const window = shownOf(place, pick, unseen);
  const loud = unseen.find((alarm) => alarm.window === window);
  const { pace } = window;
  const groups = windowGroups(windows);
  const group = groups?.find((one) => one.scope === window.scope);
  const limits = group?.windows ?? windows;
  const nameOf = group ? words.periodOf : words.nameOf;
  const select = (target: PlanWindow) => choose({ key: windowKey(target), known: levelsOf(pressuresOf(place)) });
  const facts = [nameOf(window), pace.resets_at !== null && t('pace.at_reset', { time: words.when(pace.resets_at) })];
  const text = words.says(pace);
  return (
    <div
      className="pace"
      role="group"
      aria-label={planName(plan)}
      data-mood={pace.mood}
      data-loud={loud ? true : undefined}
      data-alarm={alarmsOf(place).find((alarm) => alarm.window === window)?.key}
      data-pressing={pace.pressing || undefined}
    >
      <header className="pace__top">
        <h3>{planName(plan)}</h3>
        <div className="pace__picks">
          {groups && group && (
            <Views
              label={t('pace.which_group')}
              value={group.scope}
              options={groups.map(({ scope }) => ({ id: scope, label: scope }))}
              onChange={(scope) => {
                const next = groups.find((one) => one.scope === scope)?.windows;
                if (next) select(next.find((one) => one.minutes === window.minutes) ?? next[0]!);
              }}
            />
          )}
          {limits.length > 1 ? (
            <Views
              label={t('pace.which')}
              value={windowKey(window)}
              options={limits.map((one) => ({ id: windowKey(one), label: nameOf(one) }))}
              onChange={(id) => {
                const next = limits.find((one) => windowKey(one) === id);
                if (next) select(next);
              }}
            />
          ) : <small>{facts.filter(Boolean).join(' · ')}</small>}
        </div>
        <PaceTag pace={pace} />
      </header>
      <Balance window={window} place={place} words={words} />
      <figure>
        <figcaption>{t('pace.chart_used')}</figcaption>
        <PaceChart pace={pace} words={words} label={text.replaceAll('**', '')} />
      </figure>
      <footer className="pace__foot">
        <p>{text.split('**').map((part, at) => at % 2 ? <strong key={at}>{part}</strong> : part)}</p>
        {pace.mood === 'short' && (
          <div className="pace__do" ref={actions}>
            <Button icon={ChartNoAxesColumn} onClick={state.showUse}>{t('pace.who')}</Button>
            {loud && (
              <Button kind="quiet" onClick={() => {
                actions.current?.querySelector('button')?.focus();
                state.hush(loud);
              }}>{t('pace.hush')}</Button>
            )}
          </div>
        )}
      </footer>
    </div>
  );
}

function Balance({ window, place, words }: { window: PlanWindow; place: PacePlace; words: PaceWords }) {
  const { t } = useI18n();
  const { left, used } = sharesOf(place.plan, window);
  const { pace } = window;
  const until = pace.mood === 'short' && !isOver(pace, clock()) ? pace.runs_out_at : pace.mood === 'empty' ? pace.resets_at : null;
  const seconds = useSecondsUntil(until);
  const time = countdown(seconds) ?? words.long(seconds);
  return (
    <p className="pace__hero">
      <strong>{t('plan.left', { left })}</strong>
      <span>{t('plan.used_share', { used })}</span>
      {until !== null && <span className="desk-remaining">{pace.mood === 'empty' ? `${time} ${t('pace.until_back')}` : t('pace.time_left', { time })}</span>}
    </p>
  );
}
