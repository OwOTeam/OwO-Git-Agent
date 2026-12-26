import { useEffect, useLayoutEffect, useMemo, useRef, useState, type RefObject } from 'react';
import { useI18n } from '../i18n';
import { beatAt, leftAt, lengthsOf, partSeen, placeAfter, placeBefore, type Film, type Place } from '../lib/film';

export interface Player {
  place: Place;
  beat: number;
  /** Goes on to the next step by itself. */
  auto: boolean;
  /** Time goes by right now. */
  running: boolean;
  /** Changes when a step begins anew, so that the scene does, too. */
  round: number;
  toggle: () => void;
  next: () => void;
  back: () => void;
  isFirst: boolean;
  skipChapter: () => void;
  jump: (chapter: number) => void;
  /** Milliseconds that are left in the whole film. */
  left: () => number;
  /** Part of a chapter that is over, from 0 to 1. */
  seen: (chapter: number) => number;
}

interface Options {
  film: Film;
  /** Motion is not switched off. Without it, one goes from finished picture to finished picture. */
  moving: boolean;
  /** Another window lies on top of this one. */
  covered: boolean;
  start: Place;
  auto: boolean;
  scene: RefObject<HTMLElement | null>;
  onPlace: (place: Place) => void;
  /** A chapter was watched to its end. */
  onSeen: (chapter: string) => void;
  /** Sixty times a second. */
  onTick: () => void;
  onEnd: () => void;
}

/** What comes in does come in, or a pause at the wrong moment would leave nothing to see. */
const ARRIVES = 'film-in';
/** Milliseconds between a window that comes to the front and the click that did it. */
const SAME_CLICK = 200;

/**
 * The clock of the guide. Everything that is shown follows from the place and
 * the beat. The clock itself is in `spot` and not in the state of React, so
 * that it is right however late the page is drawn.
 */
export function useFilm({ film, moving, covered, start, auto: startsAuto, scene, onPlace, onSeen, onTick, onEnd }: Options): Player {
  const { language, t } = useI18n();
  const lengths = useMemo(() => lengthsOf(film, language, t), [film, language, t]);
  const spot = useRef({ place: start, time: 0 });
  const [{ place, beat, round }, show] = useState({ place: start, beat: 0, round: 0 });
  const [auto, setAuto] = useState(startsAuto && moving);
  const [running, setRunning] = useState(moving);
  const lengthOf = ({ chapter, step }: Place) => lengths[chapter]![step]!;
  const isOver = () => spot.current.time >= lengthOf(spot.current.place);

  /** `anew`: the scene begins again, instead of going on from what it shows. */
  const go = (to: Place, anew: boolean) => {
    const { chapter } = spot.current.place;
    spot.current = { place: to, time: 0 };
    show(({ round }) => ({ place: to, beat: 0, round: anew ? round + 1 : round }));
    if (to.chapter !== chapter) onPlace(to);
  };
  /** One step on. At the end of a chapter it was seen. */
  const forward = (anew: boolean) => {
    const from = spot.current.place;
    const to = placeAfter(film, from);
    if (to?.chapter !== from.chapter) onSeen(film[from.chapter]!.id);
    if (to) go(to, anew);
    else onEnd();
    return to !== null;
  };
  const tick = (passed: number) => {
    const { current } = spot;
    current.time += passed;
    onTick();
    if (isOver()) {
      if (auto) return forward(false);
      setRunning(false);
      return false;
    }
    const now = beatAt(film[current.place.chapter]!.steps[current.place.step]!, current.time);
    show((old) => (old.beat === now ? old : { ...old, beat: now }));
    return true;
  };
  const latest = useRef(tick);
  latest.current = tick;
  useEffect(() => {
    if (!running || !moving) return;
    let last = performance.now();
    let frame = 0;
    const draw = () => {
      const at = performance.now();
      // A window that was hidden for an hour does not jump ahead.
      const passed = Math.min(at - last, 100);
      last = at;
      if (latest.current(passed)) frame = requestAnimationFrame(draw);
    };
    frame = requestAnimationFrame(draw);
    return () => cancelAnimationFrame(frame);
  }, [running, moving]);

  // What moves by itself stops and goes on together with the clock.
  useLayoutEffect(() => {
    for (const animation of scene.current?.getAnimations({ subtree: true }) ?? []) {
      if (animation instanceof CSSAnimation && animation.animationName === ARRIVES) continue;
      // At the end of a step, what moves comes to its end. The sign for "busy" has none.
      const isEndless = animation.effect?.getTiming().iterations === Infinity;
      if (running && moving) {
        if (animation.playState === 'paused') animation.play();
      } else if ((isEndless || (moving && !isOver())) && animation.playState === 'running') animation.pause();
    }
  }, [running, moving, beat, place, round]);
  useLayoutEffect(() => {
    onTick();
  }, [place, lengths, moving, auto]);

  // Another window came to the front: wait, and begin the sentence again
  // afterwards. Whoever has pressed "Pause" finds it paused.
  const isAway = useRef(false);
  const cameAt = useRef(-Infinity);
  const goes = useRef(running);
  goes.current = running;
  const leave = () => {
    if (goes.current) isAway.current = true;
    setRunning(false);
  };
  const come = () => {
    if (!isAway.current || document.hidden || covered) return;
    isAway.current = false;
    cameAt.current = performance.now();
    go(spot.current.place, true);
    setRunning(true);
  };
  const comes = useRef(come);
  comes.current = come;
  useEffect(() => {
    const back = () => comes.current();
    const look = () => (document.hidden ? leave() : back());
    addEventListener('blur', leave);
    addEventListener('focus', back);
    document.addEventListener('visibilitychange', look);
    return () => {
      removeEventListener('blur', leave);
      removeEventListener('focus', back);
      document.removeEventListener('visibilitychange', look);
    };
  }, []);
  useEffect(() => {
    if (covered) leave();
    else comes.current();
  }, [covered]);

  // The click that brings the window back goes on to what lies under it. The
  // film has begun again by then, and must not be stopped by the same click.
  const broughtBack = useRef(false);
  useEffect(() => {
    const press = () => {
      broughtBack.current = isAway.current || performance.now() - cameAt.current < SAME_CLICK;
    };
    const over = () => {
      broughtBack.current = false;
    };
    addEventListener('pointerdown', press, true);
    addEventListener('keydown', over, true);
    // After the page itself has heard of the click.
    addEventListener('click', over);
    return () => {
      removeEventListener('pointerdown', press, true);
      removeEventListener('keydown', over, true);
      removeEventListener('click', over);
    };
  }, []);

  const resume = () => {
    isAway.current = false;
    if (moving) setRunning(true);
  };
  const before = placeBefore(film, place);
  return {
    place,
    beat: moving ? beat : film[place.chapter]!.steps[place.step]!.length - 1,
    auto: auto && moving,
    running: running && moving,
    round,
    toggle: () => {
      if (!moving || broughtBack.current) return;
      if (running && auto) {
        isAway.current = false;
        return setRunning(false);
      }
      setAuto(true);
      // At the end of a step that was opened by hand, playing means the next one.
      if (!isOver() || forward(false)) resume();
    },
    next: () => {
      setAuto(false);
      if (forward(true)) resume();
    },
    back: () => {
      if (!before) return;
      setAuto(false);
      go(before, true);
      resume();
    },
    isFirst: !before,
    skipChapter: () => {
      if (place.chapter + 1 >= film.length) return onEnd();
      go({ chapter: place.chapter + 1, step: 0 }, true);
      resume();
    },
    jump: (chapter) => {
      go({ chapter, step: 0 }, true);
      resume();
    },
    left: () => leftAt(lengths, spot.current.place, spot.current.time),
    // Without motion, the step that is shown is finished.
    seen: (chapter) => partSeen(lengths, spot.current.place, moving ? spot.current.time : Infinity, chapter),
  };
}
