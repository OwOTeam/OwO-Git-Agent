import { useRef, useState, type CSSProperties, type ReactNode, type UIEvent } from 'react';
import { useI18n } from '../../i18n';
import { useLargeView } from '../../logic/largeView';
import { useKit } from '../../parts/kit';

/** Something that can be laid over its other version. */
export interface Sight {
  address: string;
  source: Blob;
  width: number;
  height: number;
  /** Size and the like, below the title. */
  facts?: string;
}

interface Props {
  name: string;
  before: Sight | null;
  after: Sight | null;
  /** Diagrams and pages are paper; pictures may be see-through. */
  paper?: boolean;
  /** More controls next to the choice of the view. */
  children?: ReactNode;
}

type Mode = 'sides' | 'slider' | 'difference';

export function Compare({ name, before, after, paper, children }: Props) {
  const { t } = useI18n();
  const { Views, Button } = useKit();
  const { open } = useLargeView();
  const [mode, setMode] = useState<Mode>('sides');
  const [share, setShare] = useState(50);
  const [actual, setActual] = useState(false);
  const area = useRef<HTMLDivElement>(null);
  const both = before && after;
  const shown = both ? mode : 'sides';

  /** Both sides show the same place. */
  const follow = (event: UIEvent<HTMLDivElement>) => {
    const { scrollLeft, scrollTop } = event.currentTarget;
    for (const other of area.current?.querySelectorAll('.sight') ?? []) {
      if (other !== event.currentTarget) other.scrollTo(scrollLeft, scrollTop);
    }
  };
  const ground = paper ? 'sight--paper' : 'sight--clear';
  const picture = (sight: Sight, side: 'before' | 'after') => (
    <img
      src={sight.address}
      width={sight.width}
      height={sight.height}
      alt={t(side === 'before' ? 'preview.alt_before' : 'preview.alt_after', { name })}
    />
  );
  /** The picture itself is the button that shows it in large. */
  const enlarge = (which: 'before' | 'after', content: ReactNode) => (
    <button
      type="button"
      className="sight__open"
      title={t('preview.enlarge')}
      aria-label={t('preview.enlarge_name', { name: both ? `${name} (${t(`preview.${which}`)})` : name })}
      onClick={() => open({ kind: 'picture', name, before, after, side: which, paper: paper ?? false })}
    >
      {content}
    </button>
  );
  const side = (sight: Sight, which: 'before' | 'after') => (
    <figure className="side-by" data-side={which}>
      <figcaption>
        <strong>{both ? t(`preview.${which}`) : t(which === 'before' ? 'preview.deleted' : 'preview.added')}</strong>
        {sight.facts && <span>{sight.facts}</span>}
      </figcaption>
      <div className={`sight ${ground} ${actual ? 'sight--actual' : ''}`} tabIndex={actual ? 0 : undefined} onScroll={follow}>
        {enlarge(which, picture(sight, which))}
      </div>
    </figure>
  );
  return (
    <div className="compare" ref={area}>
      <div className="preview-bar">
        {both && (
          <Views
            label={t('preview.compare')}
            value={mode}
            options={[
              { id: 'sides', label: t('preview.sides') },
              { id: 'slider', label: t('preview.slider') },
              { id: 'difference', label: t('preview.difference') },
            ]}
            onChange={(id) => setMode(id as Mode)}
          />
        )}
        <Button kind="quiet" onClick={() => setActual(!actual)}>
          {t(actual ? 'preview.fit' : 'preview.actual')}
        </Button>
        {children}
      </div>
      {shown === 'sides' && (
        <div className="compare__sides" data-both={both ? true : undefined}>
          {before && side(before, 'before')}
          {after && side(after, 'after')}
        </div>
      )}
      {both && shown !== 'sides' && (
        <>
          {shown === 'slider' ? (
            <label className="compare__share">
              <span>{t('preview.before')}</span>
              <input
                type="range"
                min={0}
                max={100}
                value={share}
                aria-label={t('preview.share')}
                onChange={(event) => setShare(Number(event.target.value))}
              />
              <span>{t('preview.after')}</span>
            </label>
          ) : (
            <p className="preview-note">{t('preview.difference_hint')}</p>
          )}
          <div className={`sight ${ground} ${actual ? 'sight--actual' : ''}`} tabIndex={actual ? 0 : undefined}>
            {enlarge(
              'after',
              <span
                className="layers"
                data-mode={shown}
                style={
                  {
                    '--share': `${share}%`,
                    '--before': before.width / Math.max(before.width, after.width),
                    '--after': after.width / Math.max(before.width, after.width),
                    '--full': `${Math.max(before.width, after.width)}px`,
                  } as CSSProperties
                }
              >
                {picture(before, 'before')}
                {picture(after, 'after')}
              </span>,
            )}
          </div>
        </>
      )}
    </div>
  );
}
