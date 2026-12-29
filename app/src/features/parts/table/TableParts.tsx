import type { VirtualItem } from '@tanstack/react-virtual';
import clsx from 'clsx';
import { ArrowDown, ArrowUp } from 'lucide-react';
import type { TableCell, TableRow } from '@/engine/api';
import { formatNumber, t } from '@/i18n';
import type { Sort } from './useTable';
import styles from './VirtualTable.module.css';

interface HeadProps {
  columns: string[];
  /** Positions of the columns in view. */
  places: VirtualItem[];
  /** Width of the row number column. */
  gutter: number;
  sort: Sort | null;
  onTurn: (column: number) => void;
}

/** The column name row. Clicking a name sorts by that column. */
export function TableHead({ columns, places, gutter, sort, onTurn }: HeadProps) {
  return (
    // biome-ignore lint/a11y/useSemanticElements: a two-way virtual table cannot be built with table tags
    // biome-ignore lint/a11y/useFocusableInteractive: only the buttons inside take keys
    <div role="row" className={styles.head}>
      <span className={styles.corner} style={{ width: gutter }} />
      {places.map(({ index, start, size }) => (
        // biome-ignore lint/a11y/useSemanticElements: as above
        // biome-ignore lint/a11y/useFocusableInteractive: the button inside takes keys
        <div
          key={index}
          role="columnheader"
          aria-colindex={index + 1}
          aria-sort={
            sort?.column === index ? (sort.descending ? 'descending' : 'ascending') : 'none'
          }
          className={styles.title}
          style={{ left: start + gutter, width: size }}
        >
          <button type="button" onClick={() => onTurn(index)}>
            <span>{columns[index] || t('Column {number}', { number: index + 1 })}</span>
            {sort?.column === index &&
              (sort.descending ? <ArrowDown size={12} /> : <ArrowUp size={12} />)}
          </button>
        </div>
      ))}
    </div>
  );
}

interface RowProps {
  /** `undefined` when this row has not arrived. */
  row: TableRow | undefined;
  index: number;
  top: number;
  places: VirtualItem[];
  gutter: number;
  /** The selected column, `null` when the selected cell is on another row. */
  chosen: number | null;
  /** The start of the cells' `id`. */
  idPrefix: string;
  onChoose: (column: number) => void;
  onOpen: (column: number) => void;
}

export function TableLine(props: RowProps) {
  const { row, index, top, places, gutter, chosen, idPrefix, onChoose, onOpen } = props;
  return (
    // biome-ignore lint/a11y/useSemanticElements: as above
    // biome-ignore lint/a11y/useFocusableInteractive: the whole table takes keys, the selected cell follows the arrows
    <div
      role="row"
      aria-rowindex={index + 2}
      className={styles.row}
      style={{ transform: `translateY(${top}px)` }}
    >
      <span className={styles.number} style={{ width: gutter }}>
        {row ? formatNumber(row.index + 1) : ''}
      </span>
      {places.map(({ index: column, start, size }) => (
        // biome-ignore lint/a11y/useSemanticElements: as above
        // biome-ignore lint/a11y/useFocusableInteractive: as above
        // biome-ignore lint/a11y/useKeyWithClickEvents: arrows and Enter are handled by the table
        <div
          key={column}
          id={`${idPrefix}-${index}-${column}`}
          role="gridcell"
          data-row={index}
          data-column={column}
          aria-selected={chosen === column}
          className={clsx(styles.cell, styles[row?.cells[column]?.kind ?? 'missing'])}
          style={{ left: start + gutter, width: size }}
          onClick={() => onChoose(column)}
          onDoubleClick={() => onOpen(column)}
        >
          <CellText cell={row?.cells[column]} />
        </div>
      ))}
    </div>
  );
}

function CellText({ cell }: { cell: TableCell | undefined }) {
  if (!cell) return null;
  return (
    <>
      {cell.text}
      {cell.cut && '…'}
    </>
  );
}
