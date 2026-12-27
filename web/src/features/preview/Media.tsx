import { Maximize2 } from 'lucide-react';
import { useRef, useState } from 'react';
import { useI18n } from '../../i18n';
import type { Project } from '../../api/types';
import { formatOf } from '../../lib/formats';
import { useAddress, type Place } from '../../logic/content';
import { NoFind } from '../../logic/find';
import { useLargeView } from '../../logic/largeView';
import { useKit } from '../../parts/kit';
import type { PreviewProps } from './FileContent';
import { PlayOutside } from './PlayOutside';

/** Sound and film: both versions to be played, one after the other. */
export default function Media({ project, file, before, after }: PreviewProps) {
  const shared = { project, path: file.path };
  return (
    <div className="compare__sides" data-both={before && after ? true : undefined}>
      <NoFind />
      {before && <Player {...shared} blob={before} place={file.before!} side="before" alone={!after} />}
      {after && <Player {...shared} blob={after} place={file.after!} side="after" alone={!before} />}
    </div>
  );
}

interface PlayerProps {
  project: Project;
  path: string;
  blob: Blob;
  place: Place;
  side: 'before' | 'after';
  alone: boolean;
}

function Player({ project, path, blob, place, side, alone }: PlayerProps) {
  const { t, size } = useI18n();
  const address = useAddress(blob);
  const [facts, setFacts] = useState('');
  const [failed, setFailed] = useState(false);
  /** The browser plays what it knows of a film, and that may be only the sound. */
  const [blind, setBlind] = useState(false);
  const { IconButton } = useKit();
  const { open } = useLargeView();
  const player = useRef<HTMLVideoElement>(null);
  const title = t(alone ? (side === 'before' ? 'preview.deleted' : 'preview.added') : `preview.${side}`);
  const shared = {
    src: address,
    controls: true,
    preload: 'metadata',
    'aria-label': `${path} (${title})`,
    onError: () => setFailed(true),
  };
  const film = formatOf(path) === 'video';
  const enlarge = () => {
    const here = player.current;
    if (!here) return;
    const { currentTime: at, paused, ended } = here;
    here.pause();
    const onLeave = (reached: number, playing: boolean) => {
      here.currentTime = reached;
      if (playing) here.play().catch(() => undefined);
    };
    open({ kind: 'film', name: path, source: blob, at: ended ? 0 : at, playing: !paused && !ended, onLeave });
  };
  return (
    <figure className="side-by" data-side={side}>
      <figcaption>
        <strong>{title}</strong>
        <span>{[facts, size(blob.size)].filter(Boolean).join(' · ')}</span>
        {film && !failed && (
          <span className="side-by__do">
            <IconButton icon={Maximize2} label={t('preview.enlarge')} disabled={!facts || blind} onClick={enlarge} />
          </span>
        )}
      </figcaption>
      {failed ? null : film ? (
        <video
          ref={player}
          {...shared}
          onLoadedMetadata={({ currentTarget: { duration, videoWidth, videoHeight } }) => {
            setBlind(!videoWidth);
            setFacts([videoWidth && `${videoWidth} × ${videoHeight}`, length(duration)].filter(Boolean).join(' · '));
          }}
        />
      ) : (
        <audio {...shared} onLoadedMetadata={(event) => setFacts(length(event.currentTarget.duration))} />
      )}
      {(failed || blind) && (
        <div className="side-by__else">
          <p className="preview-note">{t(failed ? 'preview.play_failed' : 'preview.no_picture')}</p>
          <PlayOutside project={project} place={place} />
        </div>
      )}
    </figure>
  );
}

function length(seconds: number) {
  if (!Number.isFinite(seconds)) return '';
  const whole = Math.round(seconds);
  return `${Math.floor(whole / 60)}:${String(whole % 60).padStart(2, '0')}`;
}
