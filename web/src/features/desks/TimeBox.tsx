import { Pause, Play } from 'lucide-react';
import { useI18n } from '../../i18n';
import type { DesksState } from '../../logic/desks';
import type { DeskWords } from '../../logic/deskWords';
import { useKit } from '../../parts/kit';
import { Times, type TimeDesk } from './Times';
import { TimesTall } from './TimesTall';

/** An arrow key moves the time by so many seconds. */
const STEP = 60;

/** The day so far. Dragging it shows how it was, and it can be played. */
export function TimeBox({ rows, state, words, isNarrow }: { rows: TimeDesk[]; state: DesksState; words: DeskWords; isNarrow: boolean }) {
  const { t } = useI18n();
  const { Button } = useKit();
  const { replay, range, at } = state;
  const isNow = replay.at === null;
  const slider = (
    <input
      type="range"
      min={range.from}
      max={range.to}
      step={STEP}
      value={at}
      aria-label={t('desks.time')}
      aria-valuetext={isNow ? t('desks.time_now', { time: words.time(at) }) : words.time(at)}
      onChange={(event) => replay.seek(event.target.valueAsNumber + STEP > range.to ? range.to : event.target.valueAsNumber)}
    />
  );
  return (
    <section className="desk-times" data-tall={isNarrow || undefined} aria-label={t('desks.times')}>
      <div className="desk-times__top">
        <h3>{t('desks.times')}</h3>
        <span className="desk-times__clock">{isNow ? t('desks.time_now', { time: words.time(at) }) : words.time(at)}</span>
        {!isNow && <Button kind="quiet" onClick={replay.toNow}>{t('desks.to_now')}</Button>}
        <Button icon={replay.isPlaying ? Pause : Play} onClick={replay.toggle}>
          {t(replay.isPlaying ? 'desks.pause' : isNow ? 'desks.play' : 'desks.go_on')}
        </Button>
      </div>
      {isNarrow ? (
        <>
          {slider}
          <TimesTall rows={rows} state={state} words={words} />
        </>
      ) : (
        <div className="desk-times__box">
          <Times rows={rows} state={state} words={words} />
          {slider}
        </div>
      )}
    </section>
  );
}
