import { ArrowDown } from 'lucide-react';
import { useEffect, useLayoutEffect, useMemo, useRef } from 'react';
import type { Project } from '../../api/types';
import { useI18n } from '../../i18n';
import { align, type Row } from '../../lib/align';
import { buildBlock, readBlocks, resolvePath, type Block } from '../../lib/markdown';
import { changedRanges, markRanges } from '../../lib/words';
import { readFile, useFrom, type Place } from '../../logic/content';
import { useKit } from '../../parts/kit';
import type { PreviewProps } from './FileContent';

/** Written text as it is meant to be read, with what changed in it. */
export default function Markdown({ project, file, before, after }: PreviewProps) {
  const { t } = useI18n();
  const { Loading, Problem, Button } = useKit();
  const list = useRef<HTMLDivElement>(null);
  const read = useFrom([before, after], async () => {
    const [one, two] = await Promise.all([before, after].map(async (blob) => (blob ? readBlocks(await blob.text()) : [])));
    return align(one!, two!, (block) => block.key);
  });
  if (read.error) return <Problem error={read.error} />;
  if (!read.data) return <Loading />;
  const both = Boolean(before && after);
  const changes = read.data.filter((row) => row.type !== 'same').length;
  /** The first change below what is visible, and from the end back to the top. */
  const next = () => {
    const all = [...(list.current?.querySelectorAll<HTMLElement>('.md-row:not([data-type=same])') ?? [])];
    const at = all.findIndex((row) => row === document.activeElement);
    const target = all[(at + 1) % all.length];
    target?.focus({ preventScroll: true });
    target?.scrollIntoView({ block: 'center' });
  };
  return (
    <div className="md">
      {both && (
        <div className="preview-bar">
          <span role="status">{changes ? t('preview.changes', { count: changes }) : t('preview.no_changes')}</span>
          {changes > 1 && (
            <Button kind="quiet" icon={ArrowDown} onClick={next}>
              {t('preview.next')}
            </Button>
          )}
        </div>
      )}
      <div className="md__page" data-both={both || undefined} ref={list}>
        {both && (
          <div className="md-heads">
            <strong>{t('preview.before')}</strong>
            <strong>{t('preview.after')}</strong>
          </div>
        )}
        {read.data.map((row, at) => (
          <Line key={at} row={row} both={both} project={project} before={file.before} after={file.after} />
        ))}
        {read.data.length === 0 && <p className="preview-note">{t('preview.no_text')}</p>}
      </div>
    </div>
  );
}

interface LineProps {
  row: Row<Block>;
  both: boolean;
  project: Project;
  before: Place | null;
  after: Place | null;
}

function Line({ row, both, project, before, after }: LineProps) {
  const { t } = useI18n();
  const external = (alt: string) => t('preview.external', { name: alt || '…' });
  const built = useMemo(() => {
    const [old, fresh] = [row.before, row.after].map((block) => block && buildBlock(block.html, { external }));
    if (row.type === 'changed' && old && fresh) {
      const ranges = changedRanges(old.textContent ?? '', fresh.textContent ?? '');
      if (ranges) {
        markRanges(old, ranges.before);
        markRanges(fresh, ranges.after);
      }
    }
    return { old, fresh };
  }, [row, t]);
  if (!both) {
    const [part, place] = built.fresh ? [built.fresh, after] : [built.old, before];
    return <Part part={part!} project={project} place={place} />;
  }
  const label = row.type === 'same' ? undefined : t(`preview.${row.type === 'removed' ? 'deleted' : row.type}`);
  return (
    <div className="md-row" data-type={row.type} tabIndex={label ? -1 : undefined} role={label && 'group'} aria-label={label}>
      <div className="md-cell md-cell--before">{built.old && <Part part={built.old} project={project} place={before} />}</div>
      <div className="md-cell md-cell--after">{built.fresh && <Part part={built.fresh} project={project} place={after} />}</div>
    </div>
  );
}

function Part({ part, project, place }: { part: DocumentFragment; project: Project; place: Place | null }) {
  const box = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    box.current?.replaceChildren(part.cloneNode(true));
  }, [part]);

  // Pictures of the project, as they were in this version.
  useEffect(() => {
    let current = true;
    const addresses: string[] = [];
    for (const image of box.current?.querySelectorAll<HTMLImageElement>('img[data-file]') ?? []) {
      const path = place && resolvePath(place.path, image.dataset.file!);
      if (!path) continue;
      readFile(project, { ...place, path })
        .then((blob) => {
          if (!current) return;
          const address = URL.createObjectURL(blob);
          addresses.push(address);
          image.src = address;
        })
        // The alternative text says what is missing.
        .catch(() => undefined);
    }
    return () => {
      current = false;
      addresses.forEach((address) => URL.revokeObjectURL(address));
    };
  }, [part, place, project]);
  return <div className="md-text" ref={box} />;
}
