import { ChevronRight } from 'lucide-react';
import {
  useEffect,
  useRef,
  useState,
  type ComponentPropsWithoutRef,
  type CSSProperties,
  type FocusEvent,
  type KeyboardEvent,
  type ReactNode,
} from 'react';
import { rowId, type TreeRow } from '../../lib/tree';
import { treeKey } from '../../lib/treeKeys';
import { FileIcon, FolderIcon } from '../../parts/FileIcon';

interface Walk {
  rows: TreeRow[];
  selected: string | undefined;
  toggle: (path: string) => void;
  onOpen: (path: string) => void;
}

/** Enter and the space bar belong to a button inside a row, and not to the row. */
const isForButton = (event: KeyboardEvent) =>
  (event.key === 'Enter' || event.key === ' ') && (event.target as HTMLElement).closest('button') !== null;

const rowAt = (target: EventTarget) =>
  (target as HTMLElement).closest<HTMLElement>('[data-row]')?.dataset.row ??
  (target as HTMLElement).closest<HTMLElement>('[data-row-owner]')?.dataset.rowOwner;

/** Tab reaches one row of a tree. From there, the arrows move, unfold and fold. */
export function useTreeWalk<Container extends HTMLElement = HTMLDivElement>({ rows, selected, toggle, onOpen }: Walk) {
  const box = useRef<Container>(null);
  /** The row the keyboard is at. */
  const [at, setId] = useState<string | null>(null);
  const setAt = (row: TreeRow) => setId(rowId(row));
  const active = rows.find((row) => rowId(row) === at) ?? rows.find((row) => rowId(row) === selected) ?? rows[0];
  const focus = (row: TreeRow, options?: FocusOptions) =>
    box.current?.querySelector<HTMLElement>(`[data-row="${CSS.escape(rowId(row))}"]`)?.focus(options);
  const go = (row: TreeRow | undefined) => {
    if (!row) return;
    setAt(row);
    focus(row);
  };
  const press = (row: TreeRow) => {
    setAt(row);
    if (row.folder) toggle(row.path);
    else onOpen(row.path);
  };
  const onKeyDown = (event: KeyboardEvent) => {
    if (isForButton(event)) return;
    // A screen reader can also put the focus on a row that Tab does not reach.
    const here = rowAt(event.target);
    const from = rows.find((row) => rowId(row) === here) ?? active;
    if (from && treeKey(event.key, rows, from, { go, toggle: (row) => toggle(row.path), press })) event.preventDefault();
  };
  /** Which row has the focus, counted from the top. */
  const held = useRef<number | null>(null);
  // Staging a file takes its row away. The focus goes on with the row that takes its place.
  useEffect(() => {
    const next = held.current !== null && document.activeElement === document.body && rows[Math.min(held.current, rows.length - 1)];
    if (next) focus(next, { preventScroll: true });
  }, [rows]);
  const following = {
    onFocus: (event: FocusEvent) => {
      const id = rowAt(event.target);
      const index = rows.findIndex((row) => rowId(row) === id);
      held.current = index < 0 ? null : index;
      if (index >= 0) setId(id!);
    },
    // Not called for a row that is taken away.
    onBlur: () => void (held.current = null),
  };
  return { box, active, setAt, go, press, onKeyDown, following };
}

interface Props extends ComponentPropsWithoutRef<'div'> {
  row: TreeRow;
  selected: boolean;
  /** With Tab. */
  reachable: boolean;
  /** In front of the picture. */
  mark?: ReactNode;
  /** A file in a searchable list, with or without a default action. */
  pathFile?: 'open' | '';
  /** After the name. */
  children?: ReactNode;
}

/** A folder or a file in a tree. */
export function TreeLine({ row, selected, reachable, mark, pathFile, children, ...rest }: Props) {
  return (
    <div
      className="tree-row"
      role="treeitem"
      aria-level={row.depth + 1}
      aria-expanded={row.folder ? row.open : undefined}
      aria-selected={selected}
      tabIndex={reachable ? 0 : -1}
      data-path={row.path}
      data-path-file={pathFile}
      data-row={rowId(row)}
      title={row.path}
      style={{ '--depth': row.depth } as CSSProperties}
      {...rest}
    >
      <span className="tree-row__fold">{row.folder && <ChevronRight size={14} aria-hidden data-open={row.open || undefined} />}</span>
      {mark}
      {row.folder ? <FolderIcon name={row.name} open={row.open} /> : <FileIcon path={row.path} />}
      <span className="tree-row__name" data-copyable={pathFile === '' || undefined}>{row.name}</span>
      {children}
    </div>
  );
}
