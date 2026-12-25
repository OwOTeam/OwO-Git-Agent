import { ChevronRight } from 'lucide-react';
import {
  useRef,
  useState,
  type ComponentPropsWithoutRef,
  type CSSProperties,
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

/** Tab reaches one row of a tree. From there, the arrows move, unfold and fold. */
export function useTreeWalk({ rows, selected, toggle, onOpen }: Walk) {
  const box = useRef<HTMLDivElement>(null);
  /** The row the keyboard is at. */
  const [at, setId] = useState<string | null>(null);
  const setAt = (row: TreeRow) => setId(rowId(row));
  const active = rows.find((row) => rowId(row) === at) ?? rows.find((row) => rowId(row) === selected) ?? rows[0];
  const go = (row: TreeRow | undefined) => {
    if (!row) return;
    setAt(row);
    box.current?.querySelector<HTMLElement>(`[data-row="${CSS.escape(rowId(row))}"]`)?.focus();
  };
  const press = (row: TreeRow) => {
    setAt(row);
    if (row.folder) toggle(row.path);
    else onOpen(row.path);
  };
  const onKeyDown = (event: KeyboardEvent) => {
    // A screen reader can also put the focus on a row that Tab does not reach.
    const here = (event.target as HTMLElement).closest<HTMLElement>('[data-row]')?.dataset.row;
    const from = rows.find((row) => rowId(row) === here) ?? active;
    if (from && treeKey(event.key, rows, from, { go, toggle: (row) => toggle(row.path), press })) event.preventDefault();
  };
  return { box, active, setAt, go, press, onKeyDown };
}

interface Props extends ComponentPropsWithoutRef<'div'> {
  row: TreeRow;
  selected: boolean;
  /** With Tab. */
  reachable: boolean;
  /** In front of the picture. */
  mark?: ReactNode;
  /** After the name. */
  children?: ReactNode;
}

/** A folder or a file in a tree. */
export function TreeLine({ row, selected, reachable, mark, children, ...rest }: Props) {
  return (
    <div
      className="tree-row"
      role="treeitem"
      aria-level={row.depth + 1}
      aria-expanded={row.folder ? row.open : undefined}
      aria-selected={selected}
      tabIndex={reachable ? 0 : -1}
      data-path={row.path}
      data-row={rowId(row)}
      title={row.path}
      style={{ '--depth': row.depth } as CSSProperties}
      {...rest}
    >
      <span className="tree-row__fold">{row.folder && <ChevronRight size={14} aria-hidden data-open={row.open || undefined} />}</span>
      {mark}
      {row.folder ? <FolderIcon name={row.name} open={row.open} /> : <FileIcon path={row.path} />}
      <span className="tree-row__name">{row.name}</span>
      {children}
    </div>
  );
}
