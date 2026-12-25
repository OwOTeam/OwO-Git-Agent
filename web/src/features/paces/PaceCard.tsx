import { useRef, useState } from 'react';
import type { PaceOutlook } from '../../api/pace';
import type { PlanWindow } from '../../api/types';
import { useI18n } from '../../i18n';
import { countdown, usedOf, windowKey, type PacePlace } from '../../lib/pace';
import type { PaceWords } from '../../logic/pace';
import { planName } from '../../logic/plans';
import { useKit } from '../../parts/kit';
import { PACES } from '../../parts/results';
import { PaceChart, useSecondsUntil } from './PaceChart';

interface PaceCardProps {
  place: PacePlace;
  words: PaceWords;
  isLoud: boolean;
  onHush: () => void;
  onShowUse: () => void;
}

/** One account: how much is used, where that leads, and what to do. */
export function PaceCard({ place, words, isLoud, onHush, onShowUse }: PaceCardProps) {
  const { t } = useI18n();
  const { Button, Views } = useKit();
  const [chosen, choose] = useState<string | null>(null);
  const actions = useRef<HTMLDivElement>(null);
  const { plan, windows, first } = place;
  const window = windows.find((one) => windowKey(one) === chosen) ?? first;
  const { pace } = window;
  const isAlarm = pace.mood === 'short';
  const facts = [words.nameOf(window), pace.resets_at !== null && t('pace.at_reset', { time: words.when(pace.resets_at) })];
  return (
    <div className="pace" role="group" aria-label={planName(plan)} data-mood={pace.mood} data-loud={(isLoud && window === first) || undefined} data-pressing={pace.pressing || undefined}>
      <header className="pace__top">
        <h3>{planName(plan)}</h3>
        {windows.length > 1 ? (
          <Views label={t('pace.which')} value={windowKey(window)} options={windows.map((one) => ({ id: windowKey(one), label: words.nameOf(one) }))} onChange={choose} />
        ) : (
          <small>{facts.filter(Boolean).join(' · ')}</small>
        )}
        <PaceTag pace={pace} />
      </header>
      <Hero window={window} words={words} />
      <PaceChart pace={pace} words={words} label={plain(words.says(pace))} />
      <footer className="pace__foot">
        <p><Marked text={words.says(pace)} /></p>
        {isAlarm && (
          <div className="pace__do" ref={actions}>
            <Button kind="primary" onClick={onShowUse}>{t('pace.who')}</Button>
            {isLoud && window === first && (
              <Button
                onClick={() => {
                  // This button goes away, and the keyboard stays here.
                  actions.current?.querySelector('button')?.focus();
                  onHush();
                }}
              >
                {t('pace.hush')}
              </Button>
            )}
          </div>
        )}
      </footer>
    </div>
  );
}

export function PaceTag({ pace }: { pace: PaceOutlook }) {
  const { t } = useI18n();
  const { Tag } = useKit();
  return <Tag {...PACES[pace.mood]}>{t(`pace.mood_${pace.mood}`)}</Tag>;
}

/** The share that is used. In an alarm, the time that is left; when nothing is, the time until it comes back. */
function Hero({ window, words }: { window: PlanWindow; words: PaceWords }) {
  const { t } = useI18n();
  const { pace } = window;
  const used = usedOf(window);
  const until = pace.mood === 'short' ? pace.runs_out_at : pace.mood === 'empty' ? pace.resets_at : null;
  const left = useSecondsUntil(until);
  if (until === null) {
    return (
      <p className="pace__hero">
        <strong>{used}%</strong> <span>{t('pace.used')}</span>
      </p>
    );
  }
  return (
    <p className="pace__hero">
      <strong data-long={countdown(left) === null || undefined}>{countdown(left) ?? words.long(left)}</strong>{' '}
      <span>{pace.mood === 'empty' ? t('pace.until_back') : t('pace.until_out', { used })}</span>
    </p>
  );
}

const plain = (text: string) => text.replaceAll('**', '');

/** Words between two pairs of stars stand out. */
function Marked({ text }: { text: string }) {
  return text.split('**').map((part, at) => (at % 2 ? <strong key={at}>{part}</strong> : part));
}
