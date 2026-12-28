import { ArrowLeft, ArrowRight, ChevronsRight, Pause, Play } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import { useI18n } from '../../../i18n';
import { useMotionIsOn } from '../../../lib/appearance';
import { roughly, sentenceOf, stepCount, stepNumber } from '../../../lib/film';
import { EDITION, NAME } from '../../../lib/version';
import { remember, rememberSeen } from '../../../lib/watched';
import { useTopWindow } from '../../../lib/windows';
import { useFilm } from '../../../logic/film';
import { useGuide, type Showing } from '../../../logic/guide';
import { CloseButton } from '../../../parts/CloseButton';
import { useKit } from '../../../parts/kit';
import { Pointer } from './parts';
import { SCENES } from './scenes';

/** Milliseconds until a screen reader knows of a new area. */
const LISTENS = 150;

interface Props {
  showing: Showing;
  onSkip: () => void;
}

/** The guide while it plays: a sentence, a picture, the chapters and the controls. */
export function Player({ showing, onSkip }: Props) {
  const { t, language } = useI18n();
  const { Button, names } = useKit();
  const { way, end } = useGuide();
  const { chapters: film, kind } = showing;
  const box = useRef<HTMLDivElement>(null);
  const scene = useRef<HTMLDivElement>(null);
  const rest = useRef<HTMLSpanElement>(null);
  const bar = useRef<HTMLOListElement>(null);
  const controls = useRef<HTMLDivElement>(null);
  const moving = useMotionIsOn();
  const top = useTopWindow();
  const covered = top !== null && box.current !== null && !top.contains(box.current);
  const player = useFilm({
    film,
    moving,
    covered,
    start: showing.start,
    auto: showing.auto,
    scene,
    onPlace: ({ chapter }) => kind === 'basic' && remember({ stopped: film[chapter]!.id }),
    onSeen: rememberSeen,
    onTick: () => draw.current(),
    onEnd: end,
  });
  const { place, beat, auto, running, round } = player;
  const chapter = film[place.chapter]!;
  const isPlaying = running && auto;

  // Sixty times a second, so past React.
  const draw = useRef(() => {});
  draw.current = () => {
    bar.current?.querySelectorAll<HTMLElement>('i').forEach((line, at) => {
      line.style.transform = `scaleX(${player.seen(at)})`;
    });
    if (!rest.current) return;
    const text = auto
      ? t('film.left', { time: roughly(player.left(), language) })
      : t('film.place', { at: stepNumber(film, place), of: stepCount(film) });
    if (rest.current.textContent !== text) rest.current.textContent = text;
  };
  useEffect(() => {
    draw.current();
  });

  // Where one goes on with the space bar. The window sees to it when it opens
  // (`data-focus`), and this when the film begins in a window that is open.
  useEffect(() => {
    controls.current?.querySelector<HTMLElement>('[data-focus] button')?.focus({ preventScroll: true });
  }, []);
  // Only what comes into an area that is there already is read aloud.
  const [speaks, setSpeaks] = useState(false);
  useEffect(() => {
    const timer = setTimeout(() => setSpeaks(true), LISTENS);
    return () => clearTimeout(timer);
  }, []);
  const keys = useRef((_: KeyboardEvent) => {});
  keys.current = (event) => {
    if (covered || event.altKey || event.ctrlKey || event.metaKey) return;
    const isOnButton = event.target instanceof Element && event.target.closest('button') !== null;
    if (event.key === 'ArrowRight') player.next();
    else if (event.key === 'ArrowLeft') player.back();
    // A button that has the focus is pressed instead.
    else if (event.key === ' ' && !isOnButton) player.toggle();
    else return;
    event.preventDefault();
  };
  useEffect(() => {
    // A click beside the buttons leaves nothing with the focus, so the whole page listens.
    const press = (event: KeyboardEvent) => keys.current(event);
    addEventListener('keydown', press);
    return () => removeEventListener('keydown', press);
  }, []);

  const Scene = SCENES[chapter.id];
  const key = `${chapter.id} ${round}`;
  const leaves = kind === 'chosen' ? 'film.to_list' : way === 'guide' ? 'guide.skip' : null;
  return (
    <div ref={box} className="film-player">
      <header className="film-head">
        <img src="/icon.svg" alt="" width={28} height={28} />
        <strong>
          {NAME} <small>({EDITION})</small>
        </strong>
        {kind !== 'one' && <span className={names.muted}>{t(kind === 'basic' ? 'film.basics' : 'film.extras')}</span>}
        {leaves ? <Button kind="quiet" onClick={onSkip}>{t(leaves)}</Button> : <CloseButton onClick={onSkip} />}
      </header>
      <div className="film-main">
        {/* Polite: whoever listens hears the sentence to its end before the next one. */}
        <p className="film-words" aria-live="polite">
          {speaks && (
            <span key={`${chapter.id} ${place.step}`} className="film-in">
              {t(sentenceOf(chapter.id, place.step))}
            </span>
          )}
        </p>
        {/* A click on the picture stops it and lets it go on, as with every film. The button below does the same. */}
        <div className="film-stage" data-plays={moving || undefined} onClick={player.toggle}>
          <div className="film-scene" ref={scene} inert aria-hidden data-scene={chapter.id} data-beat={`${place.step} ${beat}`}>
            <div key={key} className="film-scene__in">
              <Scene step={place.step} beat={beat} still={!moving} />
            </div>
            {moving && <Pointer key={`${key} ${place.step}`} beats={chapter.steps[place.step]!} beat={beat} />}
          </div>
        </div>
        <nav aria-label={t('film.chapters')}>
          <ol className="film-bar" ref={bar}>
            {film.map(({ id }, at) => (
              <li key={id}>
                <button
                  type="button"
                  aria-current={at === place.chapter ? 'step' : undefined}
                  aria-label={t(`film.${id}`)}
                  title={t(`film.${id}`)}
                  onClick={() => player.jump(at)}
                >
                  <b>
                    <i />
                  </b>
                  <span>{t(`film.${id}`)}</span>
                </button>
              </li>
            ))}
          </ol>
        </nav>
        <div className="film-controls" ref={controls} role="group" aria-label={t('film.controls')}>
          <span className={`film-rest ${names.muted}`} ref={rest} />
          <div className="film-buttons">
            <Button icon={ArrowLeft} disabled={player.isFirst} onClick={player.back}>
              {t('film.back')}
            </Button>
            {moving && (
              <span data-focus={auto || undefined}>
                <Button kind={auto ? 'primary' : undefined} icon={isPlaying ? Pause : Play} onClick={player.toggle}>
                  {t(isPlaying ? 'film.pause' : 'film.play')}
                </Button>
              </span>
            )}
            <span data-focus={!auto || undefined}>
              <Button kind={auto ? undefined : 'primary'} icon={ArrowRight} onClick={player.next}>
                {t('common.next')}
              </Button>
            </span>
          </div>
          {film.length > 1 ? (
            <Button kind="quiet" icon={ChevronsRight} onClick={player.skipChapter}>
              {t('film.skip_chapter')}
            </Button>
          ) : (
            <span />
          )}
        </div>
      </div>
    </div>
  );
}
