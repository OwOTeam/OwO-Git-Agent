import { useState } from 'react';
import { useI18n } from '../../i18n';
import { formatOf } from '../../lib/formats';
import { useAddress } from '../../logic/content';
import type { PreviewProps } from './FileContent';

/** Sound and film: both versions to be played, one after the other. */
export default function Media({ file, before, after }: PreviewProps) {
  return (
    <div className="compare__sides" data-both={before && after ? true : undefined}>
      {before && <Player path={file.path} blob={before} side="before" alone={!after} />}
      {after && <Player path={file.path} blob={after} side="after" alone={!before} />}
    </div>
  );
}

function Player({ path, blob, side, alone }: { path: string; blob: Blob; side: 'before' | 'after'; alone: boolean }) {
  const { t, size } = useI18n();
  const address = useAddress(blob);
  const [facts, setFacts] = useState('');
  const [failed, setFailed] = useState(false);
  const title = t(alone ? (side === 'before' ? 'preview.deleted' : 'preview.added') : `preview.${side}`);
  const shared = {
    src: address,
    controls: true,
    preload: 'metadata',
    'aria-label': `${path} (${title})`,
    onError: () => setFailed(true),
  };
  const film = formatOf(path) === 'video';
  return (
    <figure className="side-by" data-side={side}>
      <figcaption>
        <strong>{title}</strong>
        <span>{[facts, size(blob.size)].filter(Boolean).join(' · ')}</span>
      </figcaption>
      {failed ? (
        <p className="preview-note">{t('error.preview_failed')}</p>
      ) : film ? (
        <video
          {...shared}
          onLoadedMetadata={({ currentTarget: { duration, videoWidth, videoHeight } }) =>
            setFacts(`${videoWidth} × ${videoHeight} · ${length(duration)}`)
          }
        />
      ) : (
        <audio {...shared} onLoadedMetadata={(event) => setFacts(length(event.currentTarget.duration))} />
      )}
    </figure>
  );
}

function length(seconds: number) {
  if (!Number.isFinite(seconds)) return '';
  const whole = Math.round(seconds);
  return `${Math.floor(whole / 60)}:${String(whole % 60).padStart(2, '0')}`;
}
