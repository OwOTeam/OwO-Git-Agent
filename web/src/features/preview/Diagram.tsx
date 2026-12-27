import { useMemo, useState } from 'react';
import { ApiError } from '../../api/client';
import { useI18n } from '../../i18n';
import { comparePages, nameOf, pairPages, type Change, type PagePair } from '../../lib/drawio/compare';
import { NotADiagram, readPages, xmlInPng, type Page } from '../../lib/drawio/read';
import { drawPage } from '../../lib/drawio/render';
import { useAddress, useFrom } from '../../logic/content';
import { NoFind } from '../../logic/find';
import { useKit } from '../../parts/kit';
import { Compare, type Sight } from './Compare';
import type { PreviewProps } from './FileContent';
import Picture from './Picture';

/** Diagrams of draw.io: what changed in them, not in their XML. */
export default function Diagram(props: PreviewProps) {
  const { Loading, Problem } = useKit();
  const { before, after } = props;
  const picture = (after ?? before)?.type.startsWith('image/');
  const read = useFrom([before, after], async () => {
    try {
      return pairPages(await pagesOf(before), await pagesOf(after));
    } catch (error) {
      if (!(error instanceof NotADiagram)) throw error;
      // Only named like one: then the picture itself is all there is.
      if (picture) return null;
      throw new ApiError('preview_failed', error.message);
    }
  });
  if (read.error) return <Problem error={read.error} />;
  if (read.data === undefined) return <Loading />;
  return read.data ? <Pages {...props} pairs={read.data} /> : <Picture {...props} />;
}

async function pagesOf(blob: Blob | null): Promise<Page[]> {
  if (!blob) return [];
  if (blob.type !== 'image/png') return readPages(await blob.text());
  const xml = await xmlInPng(new Uint8Array(await blob.arrayBuffer()));
  if (!xml) throw new NotADiagram('no diagram in the picture');
  return readPages(xml);
}

/** Room around the drawing for marks and labels beside shapes. */
const MARGIN = 24;

function drawBoth(pair: PagePair | undefined, changes: Change[]) {
  const sides = [pair?.before, pair?.after].map((page) => page && drawPage(page, changes));
  const boxes = sides.flatMap((side) => (side ? [side.bounds] : []));
  const left = Math.min(...boxes.map((box) => box.x)) - MARGIN;
  const top = Math.min(...boxes.map((box) => box.y)) - MARGIN;
  // One frame for both, so that every shape is at the same place.
  const frame = {
    x: left,
    y: top,
    width: Math.max(...boxes.map((box) => box.x + box.width)) + MARGIN - left,
    height: Math.max(...boxes.map((box) => box.y + box.height)) + MARGIN - top,
  };
  const [before, after] = sides.map((side) =>
    side ? new Blob([side.svg(frame)], { type: 'image/svg+xml' }) : null,
  );
  const simplified = Math.max(...sides.map((side) => side?.simplified ?? 0));
  return { frame, before: before ?? null, after: after ?? null, simplified };
}

function Pages({ file, pairs, before, after }: PreviewProps & { pairs: PagePair[] }) {
  const { t } = useI18n();
  const { Problem } = useKit();
  const both = Boolean(before && after);
  const all = useMemo(() => pairs.map((pair) => (both ? comparePages(pair) : [])), [both, pairs]);
  const firstChanged = all.findIndex((changes, at) => changes.length || !pairs[at]!.before || !pairs[at]!.after);
  const [chosen, setChosen] = useState<number | null>(null);
  const at = chosen !== null && chosen < pairs.length ? chosen : Math.max(firstChanged, 0);
  const pair = pairs[at];
  const changes = all[at] ?? [];

  const drawn = useMemo(() => {
    try {
      return drawBoth(pair, changes);
    } catch (error) {
      return new ApiError('preview_failed', String(error));
    }
  }, [changes, pair]);
  const pictures = drawn instanceof ApiError ? null : drawn;
  const addresses = {
    before: useAddress(pictures?.before ?? null),
    after: useAddress(pictures?.after ?? null),
  };
  if (!pair) return <p className="preview-note">{t('diagram.empty')}</p>;
  if (drawn instanceof ApiError) return <Problem error={drawn} />;
  const sight = (address: string | undefined, source: Blob | null): Sight | null =>
    address && source ? { address, source, width: drawn.frame.width, height: drawn.frame.height } : null;
  return (
    <>
      {!both && <NoFind />}
      <Compare name={file.path} paper before={sight(addresses.before, drawn.before)} after={sight(addresses.after, drawn.after)}>
        {pairs.length > 1 && (
          <label className="preview-pick">
            <span>{t('diagram.page')}</span>
            <select value={at} onChange={(event) => setChosen(Number(event.target.value))}>
              {pairs.map((item, index) => (
                <option key={index} value={index}>
                  {(item.after ?? item.before)!.name || index + 1}
                  {all[index]!.length ? ` (${all[index]!.length})` : ''}
                </option>
              ))}
            </select>
          </label>
        )}
      </Compare>
      {drawn.simplified > 0 && <p className="preview-note">{t('diagram.simplified', { count: drawn.simplified })}</p>}
      {both && pair.before && pair.after && <Changes changes={changes} pair={pair} />}
    </>
  );
}

const SIGNS = { added: '+', removed: '−', changed: '~' };

/** The same as the picture in words. */
function Changes({ changes, pair }: { changes: Change[]; pair: PagePair }) {
  const { t } = useI18n();
  if (!changes.length) return <p className="preview-note">{t('diagram.same')}</p>;
  return (
    <section className="diagram-changes" aria-label={t('diagram.changes', { count: changes.length })}>
      <strong>{t('diagram.changes', { count: changes.length })}</strong>
      <ul>
        {changes.map((change) => {
          const old = change.before && nameOf(change.before, pair.before);
          const now = change.after && nameOf(change.after, pair.after);
          const renamed = change.aspects.includes('text') && old && now;
          return (
            <li key={change.id}>
              <span className="change-sign" data-type={change.type} aria-hidden>
                {SIGNS[change.type]}
              </span>
              <span>
                {t(`diagram.${change.type}`)}: {t(`diagram.${change.kind}`)}{' '}
                <strong>{renamed ? `${old} → ${now}` : now || old || t('diagram.unnamed')}</strong>
                {change.aspects.length > 0 && (
                  <span className="change-what"> · {change.aspects.map((aspect) => t(`diagram.of.${aspect}`)).join(', ')}</span>
                )}
              </span>
            </li>
          );
        })}
      </ul>
    </section>
  );
}
