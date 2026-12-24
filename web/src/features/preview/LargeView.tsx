import { Maximize, Minus, Plus, Scan, X } from 'lucide-react';
import { useEffect, useId, useLayoutEffect, useRef, useState, type KeyboardEventHandler, type ReactNode, type RefObject } from 'react';
import { useI18n } from '../../i18n';
import { showWindow } from '../../lib/windows';
import { useAddress } from '../../logic/content';
import { useLargeView, type LargeFilm, type LargePicture, type Shot } from '../../logic/largeView';
import { useZoom } from '../../logic/zoom';
import { useKit } from '../../parts/kit';

/** A picture or a film over the whole window. Only one at a time. */
export function LargeView() {
  const { shown, close } = useLargeView();
  if (!shown) return null;
  return shown.kind === 'film' ? <Film film={shown} onClose={close} /> : <Picture picture={shown} onClose={close} />;
}

interface FrameProps {
  name: string;
  facts?: string;
  head?: RefObject<HTMLElement | null>;
  onClose: () => void;
  onKeyDown?: KeyboardEventHandler;
  children: ReactNode;
}

/** The browser keeps the focus inside and closes it on Escape. */
function Frame({ name, facts, head, onClose, onKeyDown, children }: FrameProps) {
  const { t } = useI18n();
  const { IconButton } = useKit();
  const dialog = useRef<HTMLDialogElement>(null);
  const heading = useId();
  useEffect(() => {
    const element = dialog.current!;
    const before = document.activeElement;
    const close = showWindow(element);
    element.querySelector('h2')!.focus();
    return () => {
      close();
      // What was clicked, so that the keyboard goes on from there.
      if (before instanceof HTMLElement) before.focus();
    };
  }, []);
  return (
    <dialog
      ref={dialog}
      className="large-view"
      aria-labelledby={heading}
      onKeyDown={onKeyDown}
      onCancel={(event) => {
        event.preventDefault();
        onClose();
      }}
    >
      {children}
      <header className="large-view__head" ref={head}>
        <div className="large-view__name">
          <h2 id={heading} tabIndex={-1}>
            {name}
          </h2>
          {facts && <span>{facts}</span>}
        </div>
        <div className="large-view__close">
          <IconButton icon={X} label={t('common.close')} onClick={onClose} />
        </div>
      </header>
    </dialog>
  );
}

const isDrawing = (shot: Shot | null) =>
  shot !== null && (typeof shot.source === 'string' ? /^data:image\/svg/i.test(shot.source) : shot.source.type === 'image/svg+xml');

function Picture({ picture, onClose }: { picture: LargePicture; onClose: () => void }) {
  const { t, percent } = useI18n();
  const { Button, IconButton, Views } = useKit();
  const { name, before, after, paper } = picture;
  const [side, setSide] = useState(picture.side);
  const head = useRef<HTMLElement>(null);
  const foot = useRef<HTMLDivElement>(null);
  const both = before !== null && after !== null;
  const shots = [before, after].filter((shot) => shot !== null);
  const { stage, view, smooth, fits, only, toggle, larger, smaller, onKeyDown, handlers } = useZoom({
    picture: {
      width: Math.max(...shots.map((shot) => shot.width)),
      height: Math.max(...shots.map((shot) => shot.height)),
    },
    drawing: isDrawing(before) || isDrawing(after),
    head,
    foot,
    onBlank: onClose,
  });
  const now = (side === 'before' ? before : after) ?? after ?? before!;
  const layer = (shot: Shot | null, which: 'before' | 'after') =>
    shot &&
    view && (
      <Layer
        shot={shot}
        hidden={shot !== now}
        paper={paper}
        alt={both ? t(which === 'before' ? 'preview.alt_before' : 'preview.alt_after', { name }) : name}
        style={{
          width: shot.width * view.scale,
          height: shot.height * view.scale,
          transform: `translate(${view.x}px, ${view.y}px)`,
        }}
      />
    );
  return (
    <Frame name={name} facts={`${now.width} × ${now.height}`} head={head} onClose={onClose} onKeyDown={onKeyDown}>
      <div className="large-view__stage" ref={stage} data-smooth={smooth || undefined} {...handlers}>
        {layer(before, 'before')}
        {layer(after, 'after')}
      </div>
      <div className="large-view__foot" ref={foot}>
        {both && (
          <Views
            label={t('preview.version')}
            value={side}
            options={[
              { id: 'before', label: t('preview.before') },
              { id: 'after', label: t('preview.after') },
            ]}
            onChange={(id) => setSide(id as 'before' | 'after')}
          />
        )}
        <div className="large-view__zoom" role="group" aria-label={t('preview.zoom')}>
          <IconButton icon={Minus} label={t('preview.smaller')} onClick={smaller} />
          <span className="large-view__scale">{percent(view?.scale ?? 1, 1)}</span>
          <IconButton icon={Plus} label={t('preview.larger')} onClick={larger} />
        </div>
        <Button kind="quiet" icon={fits ? Scan : Maximize} disabled={only} onClick={toggle}>
          {t(fits ? 'preview.actual' : 'preview.fit_window')}
        </Button>
      </div>
    </Frame>
  );
}

interface LayerProps {
  shot: Shot;
  hidden: boolean;
  paper: boolean;
  alt: string;
  style: { width: number; height: number; transform: string };
}

/** Both versions are ready, so that switching between them shows only what changed. */
function Layer({ shot, hidden, paper, alt, style }: LayerProps) {
  const { source } = shot;
  const made = useAddress(typeof source === 'string' ? null : source);
  return (
    <img
      src={typeof source === 'string' ? source : made}
      alt={alt}
      draggable={false}
      className={paper ? 'sight--paper' : 'sight--clear'}
      data-hidden={hidden || undefined}
      // Few points on much space: whoever looks this closely wants to see each of them.
      data-points={(style.width / shot.width >= 4 && !isDrawing(shot)) || undefined}
      style={style}
    />
  );
}

function Film({ film, onClose }: { film: LargeFilm; onClose: () => void }) {
  const address = useAddress(film.source);
  const video = useRef<HTMLVideoElement>(null);
  // Read before the player leaves the page, because that stops it.
  useLayoutEffect(() => {
    const element = video.current;
    if (!element || !address) return;
    element.currentTime = film.at;
    // Refused only if nobody has clicked anything yet; then it waits.
    if (film.playing) element.play().catch(() => undefined);
    return () => film.onLeave(element.currentTime, !element.paused && !element.ended);
  }, [address, film]);
  return (
    <Frame name={film.name} onClose={onClose}>
      <div className="large-view__film" onClick={(event) => event.target === event.currentTarget && onClose()}>
        {address && <video ref={video} src={address} controls aria-label={film.name} />}
      </div>
    </Frame>
  );
}
