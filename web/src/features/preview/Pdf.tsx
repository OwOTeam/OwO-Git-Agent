import { ChevronLeft, ChevronRight } from 'lucide-react';
import { useEffect, useMemo, useState } from 'react';
import type { PDFDocumentProxy } from 'pdfjs-dist';
import { toApiError, type ApiError } from '../../api/client';
import { useI18n } from '../../i18n';
import { align, type Row } from '../../lib/align';
import { MOST_COMPARED, drawPdfPage, fingerprints, openPdf } from '../../lib/pdf';
import { useAddress } from '../../logic/content';
import { NoFind } from '../../logic/find';
import { useKit } from '../../parts/kit';
import { Compare, type Sight } from './Compare';
import type { PreviewProps } from './FileContent';

type Pages = Row<number>[];

/** Documents page by page. Pages that look different are found by drawing. */
export default function Pdf({ file, before, after }: PreviewProps) {
  const { t } = useI18n();
  const { Loading, Problem, Button } = useKit();
  const [one, two] = [usePdf(before), usePdf(after)];
  const rows = usePages(one.pdf, two.pdf, Boolean(before && after));
  const [at, setAt] = useState<number | null>(null);
  const changed = useMemo(() => rows?.rows.flatMap((row, index) => (row.type === 'same' ? [] : [index])) ?? [], [rows]);

  const error = one.error ?? two.error;
  if (error) return <Problem error={error} />;
  if ((before && !one.pdf) || (after && !two.pdf) || !rows) return <Loading />;
  const count = rows.rows.length;
  const shown = Math.min(at ?? changed[0] ?? 0, count - 1);
  const row = rows.rows[shown];
  const both = Boolean(before && after);
  return (
    <>
      <NoFind />
      <div className="preview-bar">
        <Button icon={ChevronLeft} disabled={shown <= 0} onClick={() => setAt(shown - 1)}>
          {t('pdf.previous')}
        </Button>
        <Button icon={ChevronRight} disabled={shown >= count - 1} onClick={() => setAt(shown + 1)}>
          {t('pdf.next')}
        </Button>
        <label className="preview-pick">
          <span>{t('pdf.page')}</span>
          <select value={shown} onChange={(event) => setAt(Number(event.target.value))}>
            {rows.rows.map((item, index) => (
              <option key={index} value={index}>
                {item.after ?? item.before}
                {both && item.type !== 'same' && rows.compared
                  ? ` · ${t(`preview.${item.type === 'removed' ? 'deleted' : item.type}`)}`
                  : ''}
              </option>
            ))}
          </select>
        </label>
        {both && (
          <span role="status">
            {!rows.compared
              ? t(rows.running ? 'pdf.comparing' : 'pdf.too_many', { count: MOST_COMPARED })
              : changed.length
                ? t('pdf.changed', { count: changed.length })
                : t('pdf.same')}
          </span>
        )}
      </div>
      {row && <PageView key={shown} name={file.path} row={row} before={one.pdf} after={two.pdf} />}
    </>
  );
}

function usePdf(blob: Blob | null) {
  const [state, setState] = useState<{ blob: Blob; pdf?: PDFDocumentProxy; error?: ApiError }>();
  useEffect(() => {
    if (!blob) return;
    let current = true;
    const opened = openPdf(blob);
    opened.then(
      (pdf) => current && setState({ blob, pdf }),
      (error) => current && setState({ blob, error: toApiError(error) }),
    );
    return () => {
      current = false;
      opened.then((pdf) => pdf.loadingTask.destroy()).catch(() => undefined);
    };
  }, [blob]);
  const fits = blob !== null && state?.blob === blob;
  return { pdf: fits ? state.pdf : undefined, error: fits ? state.error : undefined };
}

/** Which page belongs to which. Until that is known, they go by number. */
function usePages(before: PDFDocumentProxy | undefined, after: PDFDocumentProxy | undefined, both: boolean) {
  const [found, setFound] = useState<{ before: unknown; after: unknown; rows: Pages }>();
  const tooMany = Math.max(before?.numPages ?? 0, after?.numPages ?? 0) > MOST_COMPARED;
  useEffect(() => {
    if (!before || !after || tooMany) return;
    let stopped = false;
    void Promise.all([before, after].map((pdf) => fingerprints(pdf, () => stopped)))
      .then(([left, right]) => {
        if (stopped) return;
        const numbers = (prints: string[]) => prints.map((_, index) => index + 1);
        const rows = align(
          numbers(left!).map((number) => ({ number, print: left![number - 1]! })),
          numbers(right!).map((number) => ({ number, print: right![number - 1]! })),
          (page) => page.print,
        );
        setFound({
          before,
          after,
          rows: rows.map((row) => ({ type: row.type, before: row.before?.number, after: row.after?.number })),
        });
      })
      .catch(() => undefined);
    return () => {
      stopped = true;
    };
  }, [after, before, tooMany]);

  return useMemo(() => {
    if (both ? !before || !after : !before && !after) return null;
    if (both && found?.before === before && found?.after === after) {
      return { rows: found!.rows, compared: true, running: false };
    }
    const count = Math.max(before?.numPages ?? 0, after?.numPages ?? 0);
    const rows: Pages = Array.from({ length: count }, (_, index) => ({
      type: 'same',
      before: index < (before?.numPages ?? 0) ? index + 1 : undefined,
      after: index < (after?.numPages ?? 0) ? index + 1 : undefined,
    }));
    return { rows, compared: false, running: !tooMany };
  }, [after, before, both, found, tooMany]);
}

interface PageViewProps {
  name: string;
  row: Row<number>;
  before: PDFDocumentProxy | undefined;
  after: PDFDocumentProxy | undefined;
}

function PageView({ name, row, before, after }: PageViewProps) {
  const { t } = useI18n();
  const { Loading, Problem } = useKit();
  const one = usePagePicture(before, row.before);
  const two = usePagePicture(after, row.after);
  const error = one.error ?? two.error;
  if (error) return <Problem error={error} />;
  if ((row.before && before && !one.sight) || (row.after && after && !two.sight)) return <Loading />;
  const withFacts = (sight: Sight | null, number: number | undefined) =>
    sight && { ...sight, facts: `${t('pdf.page')} ${number}` };
  return (
    <Compare name={name} paper before={withFacts(one.sight, row.before)} after={withFacts(two.sight, row.after)} />
  );
}

function usePagePicture(pdf: PDFDocumentProxy | undefined, number: number | undefined) {
  const [drawn, setDrawn] = useState<{ blob: Blob; width: number; height: number; number: number; pdf: unknown }>();
  const [error, setError] = useState<ApiError>();
  useEffect(() => {
    if (!pdf || !number) return;
    let current = true;
    drawPdfPage(pdf, number).then(
      (page) => current && setDrawn({ ...page, number, pdf }),
      (reason) => current && setError(toApiError(reason)),
    );
    return () => {
      current = false;
    };
  }, [number, pdf]);
  const fits = drawn && drawn.number === number && drawn.pdf === pdf;
  const address = useAddress(fits ? drawn.blob : null);
  const sight: Sight | null = fits && address ? { address, source: drawn.blob, width: drawn.width, height: drawn.height } : null;
  return { sight, error };
}
