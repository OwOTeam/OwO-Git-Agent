import { ArrowUpRight, ChevronRight } from 'lucide-react';
import { useEffect, useRef, useState, type CSSProperties } from 'react';
import type { Project } from '../../api/types';
import { useI18n } from '../../i18n';
import { treeKey } from '../../lib/treeKeys';
import { useOpenFile } from '../../logic/openFile';
import type { WikiState } from '../../logic/wiki';
import { useContents, type ContentsRow } from '../../logic/wikiContents';
import { Gliding } from '../../parts/Gliding';
import { useKit } from '../../parts/kit';

/** The way through a wiki. Groups can be folded, and stay as they were left. */
export function Contents({ project, state }: { project: Project; state: WikiState }) {
  const { t } = useI18n();
  const { Loading, useShowRight } = useKit();
  const showRight = useShowRight();
  const openFile = useOpenFile();
  const { rows, current, loading, toggle } = useContents(project, state);
  const box = useRef<HTMLDivElement>(null);
  /** The row the keyboard is at. Only this one can be reached with Tab. */
  const [at, setAt] = useState<string | null>(null);
  // A page can be listed twice. The line that was chosen is meant, or the first.
  const same = rows.filter((row) => row.page !== null && row.page === current);
  const here = same.find((row) => row.id === at) ?? same[0];
  const active = rows.find((row) => row.id === at) ?? here ?? rows[0];
  useEffect(() => {
    // Somebody followed a link: the keyboard goes on from the page, not from the old line.
    if (same.length && !same.some((row) => row.id === at)) setAt(null);
    box.current?.querySelector('[aria-selected=true]')?.scrollIntoView({ block: 'nearest' });
  }, [current]);
  if (loading) return <Loading />;
  if (!active) return null;

  const go = (row: ContentsRow | undefined) => {
    if (!row) return;
    setAt(row.id);
    box.current?.querySelector<HTMLElement>(`[data-row="${CSS.escape(row.id)}"]`)?.focus();
  };
  const press = (row: ContentsRow) => {
    setAt(row.id);
    if (row.file !== null && !row.gone) return openFile(row.file, row.anchor);
    if (row.url) window.open(row.url, '_blank', 'noopener,noreferrer');
    else if (row.page) state.open(row.page);
    else if (row.missing !== null) state.startCreating(row.missing);
    else if (row.folder) return toggle(row);
    else return;
    showRight();
  };
  return (
    <nav aria-label={t('wiki.contents')}>
      <Gliding as="div"
        className="toc"
        role="tree"
        aria-label={t('wiki.contents')}
        box={box}
        onKeyDown={(event) => {
          if (treeKey(event.key, rows, active, { go, toggle, press })) event.preventDefault();
        }}
      >
        {rows.map((row) => (
          <Row
            key={row.id}
            row={row}
            current={row === here}
            reachable={row === active}
            onPress={() => press(row)}
            onReach={() => setAt(row.id)}
            onFold={() => {
              setAt(row.id);
              toggle(row);
            }}
          />
        ))}
      </Gliding>
    </nav>
  );
}

interface RowProps {
  row: ContentsRow;
  current: boolean;
  reachable: boolean;
  onPress: () => void;
  onReach: () => void;
  onFold: () => void;
}

function Row({ row, current, reachable, onPress, onReach, onFold }: RowProps) {
  const { t } = useI18n();
  const leads = row.page !== null || row.missing !== null || row.url !== null || (row.file !== null && !row.gone);
  const hint = row.missing !== null ? t('wiki.missing') : row.gone ? t('wiki.gone_text', { path: row.file ?? '' }) : (row.file ?? row.url);
  return (
    <div
      className="toc__row"
      role="treeitem"
      aria-level={row.depth + 1}
      aria-expanded={row.folder ? row.open : undefined}
      aria-selected={current}
      aria-current={current ? 'page' : undefined}
      aria-disabled={!leads && !row.folder ? true : undefined}
      tabIndex={reachable ? 0 : -1}
      data-row={row.id}
      data-group={(row.folder && !leads) || undefined}
      data-missing={row.missing !== null || undefined}
      title={hint ?? undefined}
      style={{ '--depth': row.depth } as CSSProperties}
      onClick={onPress}
      onFocus={onReach}
    >
      {row.folder && (
        <span
          className="toc__fold"
          aria-hidden
          onClick={(event) => {
            event.stopPropagation();
            onFold();
          }}
        >
          <ChevronRight size={14} data-open={row.open || undefined} />
        </span>
      )}
      <span className="toc__name">{row.title}</span>
      {row.gone && <span className="toc__note">{t('wiki.gone')}</span>}
      {row.url && <ArrowUpRight size={14} aria-hidden />}
      {(row.changed || row.holds) && (
        <span className="toc__dot" role="img" aria-label={t(row.changed ? 'wiki.page_changed' : 'wiki.holds')} />
      )}
    </div>
  );
}
