import { useMemo, useRef } from 'react';
import { useI18n } from '../../i18n';
import type { Row } from '../../lib/align';
import { alignBlocks, type Block } from '../../lib/blocks';
import { formatOf } from '../../lib/formats';
import type { OfficeText } from '../../lib/office/content';
import { pairSections, pairSlides, readSlides, type SectionPair } from '../../lib/office/slides';
import { readWord } from '../../lib/office/word';
import { useFrom } from '../../logic/content';
import { useKit } from '../../parts/kit';
import { Details } from '../../parts/Unfold';
import { FileProblem } from '../files/TooLarge';
import { BlockRows, ChangeBar, type Pictures } from './Blocks';
import type { PreviewProps } from './FileContent';

/** What Word and PowerPoint files say, without the look they have in print. */
export default function Office({ project, file, before, after }: PreviewProps) {
  const { t } = useI18n();
  const { Loading } = useKit();
  const area = useRef<HTMLDivElement>(null);
  const slides = formatOf(file.path) === 'slides';
  const read = useFrom([before, after], async () => {
    const load = slides ? readSlides : readWord;
    const [one, two] = await Promise.all([before, after].map((blob) => blob && load(blob)));
    const pairs = (slides ? pairSlides : pairSections)(one?.sections ?? [], two?.sections ?? []);
    return { one, two, parts: pairs.map((pair) => ({ pair, rows: rowsOf(pair) })) };
  });
  const pictures = useMemo<Pictures>(() => {
    const from = (text: OfficeText | null | undefined) => async (part: string) => {
      const blob = await text?.picture(part);
      // Drawings of Windows, for example, which no browser can show.
      return blob?.type.startsWith('image/') ? blob : null;
    };
    return { before: from(read.data?.one), after: from(read.data?.two) };
  }, [read.data]);
  if (read.error) return <FileProblem {...{ project, file }} error={read.error} />;
  if (!read.data) return <Loading />;

  const both = Boolean(before && after);
  const { parts, one, two } = read.data;
  const changed = parts.filter(({ pair }) => pair.type !== 'same' && pair.type !== 'look').length;
  const looks = parts.some(({ pair }) => pair.type === 'look');
  const places = parts.reduce((sum, { pair, rows }) => sum + (pair.type === 'changed' ? rows.filter(isChange).length : 0), 0);
  // A part that came or went as a whole is one place.
  const count = places + parts.filter(({ pair }) => ['added', 'removed', 'moved'].includes(pair.type)).length;
  return (
    <div className="md">
      {both && (
        <ChangeBar
          area={area}
          count={count}
          text={
            !changed
              ? t(looks ? 'office.only_look' : 'office.same')
              : slides
                ? t('office.slides_changed', { count: changed })
                : t('preview.changes', { count })
          }
        />
      )}
      {(one?.tracked || two?.tracked) && <p className="preview-note">{t('office.tracked')}</p>}
      <div className="sections" ref={area}>
        {parts.map((part, at) => (
          <SectionView key={at} {...part} both={both} single={!slides && parts.length === 1} pictures={pictures} />
        ))}
        {parts.length === 0 && <p className="preview-note">{t('preview.no_text')}</p>}
      </div>
    </div>
  );
}

const rowsOf = ({ before, after }: SectionPair) => alignBlocks(before?.blocks ?? [], after?.blocks ?? []);
const isChange = (row: Row<Block>) => row.type !== 'same';

interface ViewProps {
  pair: SectionPair;
  rows: Row<Block>[];
  both: boolean;
  /** The only part needs no heading. */
  single: boolean;
  pictures: Pictures;
}

function SectionView({ pair, rows, both, single, pictures }: ViewProps) {
  const { t } = useI18n();
  const { type, before, after } = pair;
  const section = (after ?? before)!;
  const compared = both && type !== 'added' && type !== 'removed';
  const page = (
    <div className="md__page" data-both={compared || undefined}>
      {rows.length ? (
        <BlockRows rows={rows} both={compared} pictures={pictures} />
      ) : (
        <p className="preview-note">{t('office.no_words')}</p>
      )}
    </div>
  );
  if (single) return page;
  const name = section.kind === 'slide' ? t('office.slide', { number: section.number ?? 0 }) : t(`office.${section.kind}`);
  const state = both && type !== 'same' ? stateOf(pair, t) : '';
  return (
    <Details className="section" open={!both || ['added', 'removed', 'changed'].includes(type)} data-type={type}>
      <summary data-change={both && ['added', 'removed', 'moved'].includes(type) ? '' : undefined}>
        <strong>{name}</strong>
        {section.hidden && <span className="section__state">{t('office.hidden')}</span>}
        {state && <span className="section__state">{state}</span>}
      </summary>
      {page}
    </Details>
  );
}

function stateOf({ type, before }: SectionPair, t: ReturnType<typeof useI18n>['t']): string {
  if (type === 'moved') return t('office.moved', { number: before?.number ?? 0 });
  if (type === 'look') return t('office.look');
  return t(`preview.${type === 'removed' ? 'deleted' : type}`);
}
