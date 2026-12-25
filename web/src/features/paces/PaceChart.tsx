import { useLayoutEffect, useRef, useState } from 'react';
import type { PaceOutlook } from '../../api/pace';
import { useI18n } from '../../i18n';
import { drawingOf, isOver, marksOf, pathOf, widthOf, type Point } from '../../lib/pace';
import { clock, type PaceWords } from '../../logic/pace';

const HEIGHT = 124;
const PAD = { left: 4, right: 8, top: 24, bottom: 20 };
/** Between the lines of the time without anything. */
const STRIPE = 8;

const clamp = (value: number, from: number, to: number) => Math.max(from, Math.min(to, value));

/** Stripes from the top right to the bottom left, cut off at the edges. */
function stripes(left: number, right: number, top: number, floor: number): string {
  const tall = floor - top;
  let path = '';
  for (let at = left - tall; at < right; at += STRIPE) {
    const [from, to] = [Math.max(left, at), Math.min(right, at + tall)];
    if (to > from) path += `M${from.toFixed(1)} ${(floor - (from - at)).toFixed(1)}L${to.toFixed(1)} ${(floor - (to - at)).toFixed(1)}`;
  }
  return path;
}

/** What was used since the last reset, and where it leads. The sentence beside it says the same. */
export function PaceChart({ pace, words, label }: { pace: PaceOutlook; words: PaceWords; label: string }) {
  const box = useRef<HTMLDivElement>(null);
  const [width, setWidth] = useState(0);
  useLayoutEffect(() => {
    const element = box.current!;
    const watch = new ResizeObserver(() => setWidth(element.clientWidth));
    watch.observe(element);
    return () => watch.disconnect();
  }, []);
  return (
    <div className="pace__chart" ref={box} style={{ height: HEIGHT }}>
      {width > 0 && (
        <svg width={width} height={HEIGHT} viewBox={`0 0 ${width} ${HEIGHT}`} role="img" aria-label={label}>
          <Picture pace={pace} words={words} width={width} />
        </svg>
      )}
    </div>
  );
}

function Picture({ pace, words, width }: { pace: PaceOutlook; words: PaceWords; width: number }) {
  const { t, language } = useI18n();
  const [left, right, top, floor] = [PAD.left, width - PAD.right, PAD.top, HEIGHT - PAD.bottom];
  const { starts_at: start, resets_at: reset } = pace;
  const y = (used: number) => floor - (used / 100) * (floor - top);
  const frame = (
    <>
      <path data-of="axis" d={`M${left} ${floor}H${right}M${left} ${top}H${right}`} />
      <text x={left} y={top - 8}>100%</text>
    </>
  );
  const x = (at: number) => left + ((at - start!) / (reset! - start!)) * (right - left);
  const lines = start === null || reset === null ? null : drawingOf(pace, x, y);
  if (!lines) return frame;

  const read = pace.readings.at(-1)!;
  const [nowX, nowY] = lines.now;
  const resetText = t('pace.at_reset', { time: words.when(reset!) });
  const readText = words.when(read[0]);
  // The words below: the reset, then the last reading, then hours where there is room.
  const resetFrom = right + PAD.right - widthOf(resetText);
  const half = widthOf(readText) / 2;
  const readAt = clamp(nowX, left + half, right - half);
  const isReadShown = readAt + half + 8 < resetFrom;
  const taken = [[resetFrom, width], ...(isReadShown ? [[readAt - half, readAt + half]] : [])] as Point[];
  const hour = new Intl.DateTimeFormat(language, { hour: '2-digit', minute: '2-digit' });
  const day = new Intl.DateTimeFormat(language, { weekday: 'short' });
  const marks = marksOf(start!, reset!, Math.floor(width / 64))
    .map(({ at, isDay }) => ({ at: x(at), text: (isDay ? day : hour).format(at * 1000) }))
    .filter(({ at, text }) => at - widthOf(text) / 2 >= 0 && taken.every(([from, to]) => at + widthOf(text) / 2 + 8 < from || at - widthOf(text) / 2 - 8 > to));

  const gap = lines.without;
  const gapText = gap && t('pace.without', { time: words.long(reset! - (pace.runs_out_at ?? read[0])) });
  const isGapNamed = gapText && gap[1] - gap[0] > widthOf(gapText) + 12;
  const outText = isOver(pace, clock()) ? t('pace.over') : pace.runs_out_at === null ? '' : t('pace.out_at', { time: words.when(pace.runs_out_at) });
  const outAt = lines.end && clamp(lines.end[0], left + 40 + widthOf(outText) / 2, width - widthOf(outText) / 2);
  const shareText = pace.runs_out_at === null ? words.share(pace) : '';
  // Above the end, or below it where the lines need the room.
  const shareY = lines.end && (lines.end[1] - 12 > top + 14 ? lines.end[1] - 10 : lines.end[1] + 20);
  return (
    <>
      {frame}
      {gap && <path data-of="without" d={stripes(gap[0], gap[1], top, floor)} />}
      {marks.map(({ at, text }) => (
        <text key={at} x={at} y={HEIGHT - 4} textAnchor="middle">{text}</text>
      ))}
      <path data-of="reset" d={`M${right} ${top - 6}V${floor + 6}`} />
      <text data-strong x={right + PAD.right} y={HEIGHT - 4} textAnchor="end">{resetText}</text>
      <path data-of="now" d={`M${nowX} ${nowY}V${floor}`} />
      {isReadShown && <text data-strong x={readAt} y={HEIGHT - 4} textAnchor="middle">{readText}</text>}
      {lines.band.length > 0 && <path data-of="band" d={`${pathOf(lines.band)}Z`} />}
      <path data-of="wash" d={`${pathOf([...lines.guessed.slice(0, 1), ...lines.past])}L${nowX} ${floor}L${(lines.guessed[0] ?? lines.past[0]!)[0]} ${floor}Z`} />
      {lines.guessed.length > 0 && <path data-of="guessed" d={pathOf(lines.guessed)} />}
      <path data-of="past" d={pathOf(lines.past)} />
      {lines.end && <path data-of="ahead" d={pathOf([lines.now, lines.end])} />}
      {isGapNamed && <text data-strong data-halo x={(gap[0] + gap[1]) / 2} y={(top + floor) / 2 + 4} textAnchor="middle">{gapText}</text>}
      {shareText && lines.end && (
        <text data-strong data-halo x={right - 10} y={shareY!} textAnchor="end">{shareText}</text>
      )}
      {outText && <text data-strong x={outAt!} y={top - 12} textAnchor="middle">{outText}</text>}
      {lines.end && !outText && <circle data-of="end" cx={lines.end[0]} cy={lines.end[1]} r="4.5" />}
      {outText && lines.end && (
        <g data-of="out" transform={`translate(${lines.end[0]} ${lines.end[1]})`}>
          <circle r="8" />
          <path d="M-3-3l6 6M3-3l-6 6" />
        </g>
      )}
      <circle data-of="dot" cx={nowX} cy={nowY} r="5.5" />
    </>
  );
}

/** Seconds from now, for the countdown beside the picture. */
export function useSecondsUntil(at: number | null): number {
  const [now, setNow] = useState(clock);
  useLayoutEffect(() => {
    if (at === null) return;
    const look = () => document.visibilityState === 'visible' && setNow(clock());
    look();
    const timer = setInterval(look, 1_000);
    return () => clearInterval(timer);
  }, [at]);
  return at === null ? 0 : Math.max(0, at - now);
}
