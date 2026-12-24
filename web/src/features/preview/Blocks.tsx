import { ArrowDown } from 'lucide-react';
import { useEffect, useLayoutEffect, useMemo, useRef, type KeyboardEvent, type RefObject, type SyntheticEvent } from 'react';
import { useI18n } from '../../i18n';
import type { Row } from '../../lib/align';
import type { Block } from '../../lib/blocks';
import { buildBlock, type PageLink } from '../../lib/markdown';
import { changedRanges, markRanges } from '../../lib/words';
import { useLargePicture } from '../../logic/largeView';
import { useKit } from '../../parts/kit';
import { useHighlighter } from '../code';

/** Finds a picture that a text mentions. Null if it is not to be had. */
export type LoadPicture = (address: string) => Promise<Blob | null>;

export interface Pictures {
  before: LoadPicture;
  after: LoadPicture;
}

/** What a change looks like in the page, whatever kind of document it is. */
const CHANGED = '[data-change]';

/** Says how much changed and leads from one place to the next. */
export function ChangeBar({ text, count, area }: { text: string; count: number; area: RefObject<HTMLElement | null> }) {
  const { t } = useI18n();
  const { Button } = useKit();
  /** The first change below the current one, and from the end back to the top. */
  const next = () => {
    const all = [...(area.current?.querySelectorAll<HTMLElement>(CHANGED) ?? [])];
    const at = all.indexOf(document.activeElement as HTMLElement);
    const target = all[(at + 1) % all.length];
    target?.closest('details')?.setAttribute('open', '');
    target?.focus({ preventScroll: true });
    target?.scrollIntoView({ block: 'center' });
  };
  return (
    <div className="preview-bar">
      <span role="status">{text}</span>
      {count > 1 && (
        <Button kind="quiet" icon={ArrowDown} onClick={next}>
          {t('preview.next')}
        </Button>
      )}
    </div>
  );
}

interface PageProps {
  rows: Row<Block>[];
  both: boolean;
  pictures: Pictures;
  /** Finds the page a link leads to. */
  link?: (address: string) => PageLink | null;
  /** Where links to other files lead, if they can be seen somewhere. */
  outside?: (address: string) => string | null;
}

/** A text of one piece with its changes. */
export function BlockPage({ rows, both, pictures }: PageProps) {
  const { t } = useI18n();
  const area = useRef<HTMLDivElement>(null);
  const changes = rows.filter((row) => row.type !== 'same').length;
  return (
    <div className="md">
      {both && (
        <ChangeBar
          area={area}
          count={changes}
          text={changes ? t('preview.changes', { count: changes }) : t('preview.no_changes')}
        />
      )}
      <div className="md__page" data-both={both || undefined} ref={area}>
        {rows.length ? (
          <BlockRows rows={rows} both={both} pictures={pictures} />
        ) : (
          <p className="preview-note">{t('preview.no_text')}</p>
        )}
      </div>
    </div>
  );
}

export function BlockRows({ rows, both, pictures, link, outside }: PageProps) {
  const { t } = useI18n();
  return (
    <>
      {both && (
        <div className="md-heads">
          <strong>{t('preview.before')}</strong>
          <strong>{t('preview.after')}</strong>
        </div>
      )}
      {rows.map((row, at) => (
        <Line key={at} {...{ row, both, pictures, link, outside }} />
      ))}
    </>
  );
}

function Line({ row, both, pictures, link, outside }: { row: Row<Block> } & Omit<PageProps, 'rows'>) {
  const { t } = useI18n();
  const highlighter = useHighlighter([row.before, row.after].some((block) => block?.html.includes('<pre')));
  const built = useMemo(() => {
    const external = (alt: string) => t('preview.external', { name: alt || '…' });
    const [old, fresh] = [row.before, row.after].map(
      (block) => block && buildBlock(block.html, { external, link, outside }),
    );
    for (const part of [old, fresh]) if (part) highlighter?.colourBlocks(part, t('code.too_long'));
    if (row.type === 'changed' && old && fresh) {
      const ranges = changedRanges(old.textContent ?? '', fresh.textContent ?? '');
      if (ranges) {
        markRanges(old, ranges.before);
        markRanges(fresh, ranges.after);
      }
    }
    return { old, fresh };
  }, [row, t, link, outside, highlighter]);
  const before = built.old && <Part part={built.old} block={row.before!} load={pictures.before} />;
  const after = built.fresh && <Part part={built.fresh} block={row.after!} load={pictures.after} />;
  if (!both) return after ?? before;
  const label = row.type === 'same' ? undefined : t(`preview.${row.type === 'removed' ? 'deleted' : row.type}`);
  return (
    <div
      className="md-row"
      data-type={row.type}
      data-change={label && ''}
      tabIndex={label ? -1 : undefined}
      role={label && 'group'}
      aria-label={label}
    >
      <div className="md-cell md-cell--before">{before}</div>
      <div className="md-cell md-cell--after">{after}</div>
    </div>
  );
}

/** Signs and badges in a line of text are not worth a view of their own. */
const WORTH = 48;

/** Lets a picture be opened in large, with the keyboard as well. One that is a link stays a link. */
function offerLarge(image: HTMLImageElement, name: string) {
  const [wide, high] = [image.naturalWidth || 300, image.naturalHeight || 150];
  const width = Math.min(wide, Number(image.getAttribute('width')) || wide);
  if (width < WORTH || (high * width) / wide < WORTH || image.closest('a[href]')) return;
  image.dataset.large = '';
  image.tabIndex = 0;
  image.role = 'button';
  image.ariaLabel = name;
}

function Part({ part, block, load }: { part: DocumentFragment; block: Block; load: LoadPicture }) {
  const { t } = useI18n();
  const box = useRef<HTMLDivElement>(null);
  const openLarge = useLargePicture();
  /** What the pictures on the page were made of. */
  const sources = useRef(new WeakMap<HTMLImageElement, Blob>());
  useLayoutEffect(() => {
    box.current?.replaceChildren(part.cloneNode(true));
  }, [part]);

  useEffect(() => {
    let current = true;
    const addresses: string[] = [];
    for (const image of box.current?.querySelectorAll('img') ?? []) {
      const offer = () => current && offerLarge(image, t('preview.enlarge_name', { name: image.alt || '…' }));
      if (image.complete && image.naturalWidth) offer();
      else image.addEventListener('load', offer, { once: true });
    }
    for (const image of box.current?.querySelectorAll<HTMLImageElement>('img[data-file]') ?? []) {
      load(image.dataset.file!)
        .then((blob) => {
          if (!current) return;
          if (!blob) {
            // Its name says more than the sign for a broken picture.
            const note = document.createElement('span');
            note.dataset.external = '';
            note.textContent = t('preview.missing_picture', { name: image.alt || '…' });
            image.replaceWith(note);
            return;
          }
          const address = URL.createObjectURL(blob);
          addresses.push(address);
          sources.current.set(image, blob);
          image.src = address;
        })
        // The alternative text says what is missing.
        .catch(() => undefined);
    }
    return () => {
      current = false;
      addresses.forEach((address) => URL.revokeObjectURL(address));
    };
  }, [part, load, t]);
  const enlarge = (event: SyntheticEvent) => {
    const image = (event.target as Element).closest<HTMLImageElement>('img[data-large]');
    if (!image) return;
    event.preventDefault();
    void openLarge(image.alt, sources.current.get(image) ?? image.src);
  };
  const onKeys = (event: KeyboardEvent) => {
    if (event.key === 'Enter' || event.key === ' ') enlarge(event);
  };
  const text = <div className="md-text" ref={box} onClick={enlarge} onKeyDown={onKeys} />;
  if (!block.label && !block.indent && !block.mark) return text;
  return (
    <div className="md-item" data-mark={block.mark} style={{ marginInlineStart: `${(block.indent ?? 0) * 1.5}em` }}>
      {block.mark && <span className="md-item__mark">{t(`office.${block.mark}`)}</span>}
      {block.label && <span className="md-item__label">{block.label}</span>}
      {text}
    </div>
  );
}
