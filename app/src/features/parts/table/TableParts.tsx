import type { VirtualItem } from '@tanstack/react-virtual';
import clsx from 'clsx';
import { ArrowDown, ArrowUp } from 'lucide-react';
import type { TableCell, TableRow } from '@/engine/api';
import { formatNumber, t } from '@/i18n';
import type { Sort } from './useTable';
import styles from './VirtualTable.module.css';

interface HeadProps {
  columns: string[];
  /** Chỗ đặt của các cột đang được nhìn thấy. */
  places: VirtualItem[];
  /** Bề ngang của cột số thứ tự. */
  gutter: number;
  sort: Sort | null;
  onTurn: (column: number) => void;
}

/** Hàng tên cột. Bấm vào tên là xếp theo cột đó. */
export function TableHead({ columns, places, gutter, sort, onTurn }: HeadProps) {
  return (
    // biome-ignore lint/a11y/useSemanticElements: bảng cuộn ảo hai chiều không dựng được bằng thẻ table
    // biome-ignore lint/a11y/useFocusableInteractive: chỉ các nút bên trong nhận phím
    <div role="row" className={styles.head}>
      <span className={styles.corner} style={{ width: gutter }} />
      {places.map(({ index, start, size }) => (
        // biome-ignore lint/a11y/useSemanticElements: như trên
        // biome-ignore lint/a11y/useFocusableInteractive: nút bên trong nhận phím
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
  /** `undefined` khi dòng này chưa về tới. */
  row: TableRow | undefined;
  index: number;
  top: number;
  places: VirtualItem[];
  gutter: number;
  /** Cột đang chọn, `null` khi ô đang chọn nằm ở dòng khác. */
  chosen: number | null;
  /** Đầu tên `id` của các ô trong bảng. */
  idPrefix: string;
  onChoose: (column: number) => void;
  onOpen: (column: number) => void;
}

export function TableLine(props: RowProps) {
  const { row, index, top, places, gutter, chosen, idPrefix, onChoose, onOpen } = props;
  return (
    // biome-ignore lint/a11y/useSemanticElements: như trên
    // biome-ignore lint/a11y/useFocusableInteractive: cả bảng nhận phím, ô đang chọn đi theo mũi tên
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
        // biome-ignore lint/a11y/useSemanticElements: như trên
        // biome-ignore lint/a11y/useFocusableInteractive: như trên
        // biome-ignore lint/a11y/useKeyWithClickEvents: mũi tên và Enter do cả bảng nhận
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
