import { Fragment, useRef } from 'react';
import { useI18n } from '../../i18n';
import {
  compareWorkbooks,
  type CellChange,
  type GridCell,
  type GridRow,
  type LineChange,
  type SheetPair,
} from '../../lib/office/compare';
import { columnName } from '../../lib/office/formula';
import { readWorkbook, type Value, type Workbook } from '../../lib/office/workbook';
import { useFrom } from '../../logic/content';
import { useKit } from '../../parts/kit';
import { Details } from '../../parts/Unfold';
import { FileProblem } from '../files/TooLarge';
import { ChangeBar } from './Blocks';
import type { PreviewProps } from './FileContent';

const NOTHING: Workbook = { sheets: [], others: '' };
/** Unchanged rows around a change, so that it can be found in the file. */
const AROUND = 1;
/** More rows than this at once would make the page slow. */
const MOST_ROWS = 300;
const MOST_LISTED = 40;

/** Workbooks cell by cell. Rows and columns that were put in shift nothing. */
export default function Sheets({ project, file, before, after }: PreviewProps) {
  const { t } = useI18n();
  const { Loading } = useKit();
  const area = useRef<HTMLDivElement>(null);
  const read = useFrom([before, after], async () => {
    const [one, two] = await Promise.all([before, after].map((blob) => (blob ? readWorkbook(blob) : NOTHING)));
    return { pairs: compareWorkbooks(one!, two!), others: one!.others !== two!.others };
  });
  if (read.error) return <FileProblem {...{ project, file }} error={read.error} />;
  if (!read.data) return <Loading />;
  const both = Boolean(before && after);
  const { pairs, others } = read.data;
  const changed = pairs.filter((pair) => pair.type !== 'same').length;
  const places = pairs.reduce((sum, pair) => sum + (pair.before && pair.after ? pair.changes.length : 1), 0);
  return (
    <div className="md">
      {both && (
        <ChangeBar
          area={area}
          count={changed ? places : 0}
          text={changed ? t('office.sheets_changed', { count: changed }) : t(others ? 'office.only_others' : 'office.only_look')}
        />
      )}
      {both && changed > 0 && others && <p className="preview-note">{t('office.others')}</p>}
      <div className="sections" ref={area}>
        {pairs.map((pair, at) => (
          <SheetView key={at} pair={pair} both={both} />
        ))}
      </div>
    </div>
  );
}

function SheetView({ pair, both }: { pair: SheetPair; both: boolean }) {
  const { t } = useI18n();
  const { type, before, after, changes } = pair;
  const sheet = (after ?? before)!;
  const renamed = before && after && before.name !== after.name;
  const compared = both && Boolean(before && after);
  const whole = both && !compared;
  return (
    <Details className="section" open={!both || type !== 'same'} data-type={type}>
      <summary data-change={whole ? '' : undefined}>
        <strong>{renamed ? `${before.name} → ${after.name}` : sheet.name}</strong>
        {sheet.hidden && <span className="section__state">{t('office.hidden')}</span>}
        {whole && <span className="section__state">{t(`preview.${type === 'removed' ? 'deleted' : type}`)}</span>}
        {compared && changes.length > 0 && (
          <span className="section__state">{t('preview.changes', { count: changes.length })}</span>
        )}
      </summary>
      {changes.length > 0 && <ChangeList changes={changes} />}
      <Grid pair={pair} compared={compared} name={sheet.name} />
    </Details>
  );
}

/** The changes in words, with the names the cells have in Excel. */
function ChangeList({ changes }: { changes: (CellChange | LineChange)[] }) {
  const { t } = useI18n();
  return (
    <ul className="cell-changes">
      {changes.slice(0, MOST_LISTED).map((change, at) => (
        <li key={at}>
          <strong>{'of' in change ? t(`office.${change.of}_${change.type}`, { name: change.name }) : change.name}</strong>{' '}
          {'of' in change ? <span className="change-what">{change.text}</span> : <CellText change={change} />}
        </li>
      ))}
      {changes.length > MOST_LISTED && <li>{t('office.more', { count: changes.length - MOST_LISTED })}</li>}
    </ul>
  );
}

const shown = (value: Value | undefined, formula: boolean) => (formula ? value?.formula || value?.text : value?.text) || '∅';

function CellText({ change }: { change: CellChange }) {
  const { t } = useI18n();
  const formula = change.type === 'formula';
  return (
    <>
      <del>{shown(change.before, formula)}</del> → <ins>{shown(change.after, formula)}</ins>
      {change.type === 'result' && <span className="change-what"> · {t('office.result')}</span>}
    </>
  );
}

function Grid({ pair, compared, name }: { pair: SheetPair; compared: boolean; name: string }) {
  const { t } = useI18n();
  const { columns } = pair;
  const rows: (GridRow | number)[] = compared ? visible(pair.rows) : pair.rows;
  const drawn = rows.slice(0, MOST_ROWS);
  if (!pair.rows.length) return <p className="preview-note">{t('office.empty_sheet')}</p>;
  return (
    <>
      <div className="grid-box" tabIndex={0} role="region" aria-label={t('office.table', { name })}>
        <table className="grid">
          <thead>
            <tr>
              <th aria-label={t('office.row')} />
              {columns.map((column, at) => (
                <th key={at} data-type={compared ? column.type : undefined}>
                  {columnName((column.after ?? column.before)!)}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {drawn.map((row, at) => (
              <Fragment key={at}>
                {typeof row === 'number' ? (
                  <tr className="grid__gap">
                    <td colSpan={columns.length + 1}>{t('office.unchanged_rows', { count: row })}</td>
                  </tr>
                ) : (
                  <GridLine row={row} pair={pair} compared={compared} />
                )}
              </Fragment>
            ))}
          </tbody>
        </table>
      </div>
      {rows.length > drawn.length && <p className="preview-note">{t('office.rows_cut', { count: MOST_ROWS })}</p>}
    </>
  );
}

function GridLine({ row, pair, compared }: { row: GridRow; pair: SheetPair; compared: boolean }) {
  const line = compared && (row.type === 'added' || row.type === 'removed') ? row.type : undefined;
  return (
    <tr data-type={line} data-change={line && ''} tabIndex={line && -1}>
      <th scope="row">{row.after ?? row.before}</th>
      {row.cells.map((cell, at) => {
        const column = compared ? pair.columns[at]!.type : 'same';
        return <Cell key={at} cell={cell} type={line ? undefined : column === 'same' ? undefined : column} />;
      })}
    </tr>
  );
}

function Cell({ cell, type }: { cell: GridCell; type?: string }) {
  const { value, change } = cell;
  if (!change) return <td data-type={type} title={value?.formula}>{value?.text || value?.formula}</td>;
  return (
    <td data-type="changed" data-change="" tabIndex={-1} title={value?.formula}>
      <CellText change={change} />
    </td>
  );
}

/** The changed rows with what is around them. A number stands for rows left out. */
function visible(rows: GridRow[]): (GridRow | number)[] {
  const wanted = new Set<number>([0]);
  rows.forEach((row, at) => {
    if (row.type === 'same') return;
    for (let near = at - AROUND; near <= at + AROUND; near++) wanted.add(near);
  });
  const found: (GridRow | number)[] = [];
  let left = 0;
  rows.forEach((row, at) => {
    if (!wanted.has(at)) {
      left++;
      return;
    }
    if (left) found.push(left);
    left = 0;
    found.push(row);
  });
  if (left) found.push(left);
  return found;
}
