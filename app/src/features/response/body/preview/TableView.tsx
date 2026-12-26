import { useVirtualizer } from '@tanstack/react-virtual';
import clsx from 'clsx';
import { ArrowDown, ArrowUp, Copy } from 'lucide-react';
import { type KeyboardEvent, useEffect, useMemo, useRef, useState } from 'react';
import type { TableCell, TableRow, ViewOf } from '@/engine/api';
import { call } from '@/engine/client';
import { formatNumber, t } from '@/i18n';
import { copyText } from '@/ui/copy';
import { ContextMenu } from '@/ui/Menu';
import { EmptyState } from '@/ui/Notice';
import { Spinner } from '@/ui/Spinner';
import { SearchField } from '@/ui/TextField';
import { toastError } from '@/ui/toast';
import { showValue } from './OpenedValue';
import { usePages } from './pages';
import styles from './TableView.module.css';

interface Sort {
  column: number;
  descending: boolean;
}

interface Info {
  columns: string[];
  rows: number;
  found: number;
  /** Vài dòng đầu, để đoán bề ngang của từng cột. */
  sample: TableRow[];
}

const PAGE = 100;
const ROW = 28;
/** WebKit không cuộn được khung cao hơn khoảng 33 triệu điểm ảnh. */
const MOST_ROWS = 1_000_000;
const TYPING = 150;

/** Bảng dựng từ JSON là mảng object, CSV hoặc TSV. */
export function TableView({ view }: { view: ViewOf }) {
  const box = useRef<HTMLDivElement>(null);
  const [info, setInfo] = useState<Info | null>(null);
  const [isTable, setIsTable] = useState(true);
  const [sort, setSort] = useState<Sort | null>(null);
  const [typed, setTyped] = useState('');
  const [filter, setFilter] = useState('');
  const [chosen, setChosen] = useState({ row: 0, column: 0 });
  useEffect(() => {
    const timer = setTimeout(() => setFilter(typed.trim()), TYPING);
    return () => clearTimeout(timer);
  }, [typed]);

  const order = {
    view,
    filter,
    descending: sort?.descending ?? false,
    ...(sort ? { sort: sort.column } : {}),
  };
  const key = JSON.stringify(order);
  // biome-ignore lint/correctness/useExhaustiveDependencies: `key` là toàn bộ những gì đã hỏi
  useEffect(() => {
    let stale = false;
    call('response.table', { ...order, from: 0, count: PAGE }).then(
      (page) => {
        if (stale) return;
        setIsTable(page !== null);
        if (page) setInfo({ ...page, sample: page.page });
        box.current?.scrollTo({ top: 0 });
      },
      (error) => !stale && toastError(t('Chưa đọc được bảng'), error),
    );
    return () => {
      stale = true;
    };
  }, [key]);
  const pages = usePages(key, PAGE, async (from, count) => {
    const page = await call('response.table', { ...order, from, count });
    return page?.page ?? [];
  });

  const columns = info?.columns ?? NO_COLUMNS;
  const count = Math.min(info?.found ?? 0, MOST_ROWS);
  const widths = useMemo(() => widthsOf(columns, info?.sample ?? []), [columns, info]);
  const rows = useVirtualizer({
    count,
    getScrollElement: () => box.current,
    estimateSize: () => ROW,
    overscan: 12,
  });
  const cells = useVirtualizer({
    horizontal: true,
    count: columns.length,
    getScrollElement: () => box.current,
    estimateSize: (index) => widths[index] ?? 160,
    overscan: 3,
  });
  // biome-ignore lint/correctness/useExhaustiveDependencies: bề ngang đổi thì phải tính lại chỗ đặt
  useEffect(() => cells.measure(), [widths]);
  const seen = rows.getVirtualItems();
  const [firstSeen, lastSeen] = [seen[0]?.index ?? 0, seen.at(-1)?.index ?? 0];
  // biome-ignore lint/correctness/useExhaustiveDependencies: `pages` đổi mỗi lần vẽ
  useEffect(() => {
    if (count) pages.want(firstSeen, lastSeen);
  }, [firstSeen, lastSeen, count, key]);

  if (!isTable) {
    return (
      <EmptyState title={t('Nội dung này không có dạng bảng')}>
        {t('Bảng cần một danh sách các object, hoặc CSV có dưới 500 cột.')}
      </EmptyState>
    );
  }
  if (!info) return <Waiting />;

  const readRow = async (index: number) => {
    const row = pages.at(index);
    return row ? await call('response.row', { view, index: row.index }) : null;
  };
  const copyCell = async (row: number, column: number) => {
    const all = await readRow(row);
    if (all) await copyText(all[column] ?? '');
  };
  const copyRow = async (row: number) => {
    const all = await readRow(row);
    // Dán vào bảng tính thì mỗi ô vào đúng một cột.
    if (all) await copyText(all.map((cell) => cell.replace(/[\t\r\n]+/g, ' ')).join('\t'));
  };
  const openCell = async (row: number, column: number) => {
    const all = await readRow(row);
    if (all)
      await showValue(
        columns[column] || t('Cột {number}', { number: column + 1 }),
        all[column] ?? '',
      );
  };
  const choose = (row: number, column: number) => {
    const next = {
      row: Math.max(0, Math.min(count - 1, row)),
      column: Math.max(0, Math.min(columns.length - 1, column)),
    };
    setChosen(next);
    rows.scrollToIndex(next.row);
    cells.scrollToIndex(next.column);
  };
  const keyDown = (event: KeyboardEvent) => {
    const { row, column } = chosen;
    const step = { ArrowDown: [1, 0], ArrowUp: [-1, 0], ArrowRight: [0, 1], ArrowLeft: [0, -1] }[
      event.key
    ];
    const page = { PageDown: 20, PageUp: -20, Home: -count, End: count }[event.key];
    if (step) choose(row + (step[0] ?? 0), column + (step[1] ?? 0));
    else if (page) choose(row + page, column);
    else if (event.key === 'Enter') void openCell(row, column);
    else if (event.key.toLowerCase() === 'c' && (event.metaKey || event.ctrlKey)) {
      void copyCell(row, column);
    } else return;
    event.preventDefault();
  };
  const turn = (column: number) =>
    setSort((old) => {
      if (old?.column !== column) return { column, descending: false };
      return old.descending ? null : { column, descending: true };
    });

  const gutter = 24 + String(info.rows).length * 8;
  return (
    <div className={styles.table}>
      <div className={styles.bar}>
        <SearchField
          label={t('Lọc dòng')}
          value={typed}
          onChange={setTyped}
          className={styles.search}
        />
        <span role="status" className={styles.count}>
          {info.found === info.rows
            ? t('{count} dòng', { count: formatNumber(info.rows) })
            : t('{found} trong {count} dòng', {
                found: formatNumber(info.found),
                count: formatNumber(info.rows),
              })}
          {info.found > MOST_ROWS &&
            t(', chỉ hiện {most} dòng đầu', { most: formatNumber(MOST_ROWS) })}
        </span>
      </div>
      <ContextMenu
        items={(target) => {
          const cell = target.closest<HTMLElement>('[data-row]')?.dataset;
          if (!cell) return [];
          const [row, column] = [Number(cell.row), Number(cell.column)];
          setChosen({ row, column });
          return [
            { label: t('Chép ô này'), icon: Copy, onSelect: () => void copyCell(row, column) },
            { label: t('Chép cả dòng'), onSelect: () => void copyRow(row) },
            '-',
            { label: t('Xem cả ô'), onSelect: () => void openCell(row, column) },
          ];
        }}
      >
        {/* biome-ignore lint/a11y/useSemanticElements: bảng cuộn ảo hai chiều không dựng được bằng thẻ table */}
        <div
          ref={box}
          role="grid"
          tabIndex={0}
          aria-label={t('Bảng')}
          aria-rowcount={info.found + 1}
          aria-colcount={columns.length}
          className={styles.scroll}
          onKeyDown={keyDown}
        >
          <div
            role="presentation"
            className={styles.space}
            style={{ width: cells.getTotalSize() + gutter, height: rows.getTotalSize() + ROW }}
          >
            {/* biome-ignore lint/a11y/useSemanticElements: như trên */}
            {/* biome-ignore lint/a11y/useFocusableInteractive: chỉ các nút bên trong nhận phím */}
            <div role="row" className={styles.head}>
              <span className={styles.corner} style={{ width: gutter }} />
              {cells.getVirtualItems().map(({ index, start, size }) => (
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
                  <button type="button" onClick={() => turn(index)}>
                    <span>{columns[index] || t('Cột {number}', { number: index + 1 })}</span>
                    {sort?.column === index &&
                      (sort.descending ? <ArrowDown size={12} /> : <ArrowUp size={12} />)}
                  </button>
                </div>
              ))}
            </div>
            {seen.map(({ index, start }) => {
              const row = pages.at(index);
              return (
                // biome-ignore lint/a11y/useSemanticElements: như trên
                // biome-ignore lint/a11y/useFocusableInteractive: cả bảng nhận phím, ô đang chọn đi theo mũi tên
                <div
                  key={index}
                  role="row"
                  aria-rowindex={index + 2}
                  className={styles.row}
                  style={{ transform: `translateY(${start}px)` }}
                >
                  <span className={styles.number} style={{ width: gutter }}>
                    {row ? formatNumber(row.index + 1) : ''}
                  </span>
                  {cells.getVirtualItems().map(({ index: column, start, size }) => (
                    // biome-ignore lint/a11y/useSemanticElements: như trên
                    // biome-ignore lint/a11y/useFocusableInteractive: như trên
                    // biome-ignore lint/a11y/useKeyWithClickEvents: mũi tên và Enter do cả bảng nhận
                    <div
                      key={column}
                      role="gridcell"
                      data-row={index}
                      data-column={column}
                      aria-selected={chosen.row === index && chosen.column === column}
                      className={clsx(styles.cell, styles[row?.cells[column]?.kind ?? 'missing'])}
                      style={{ left: start + gutter, width: size }}
                      onClick={() => setChosen({ row: index, column })}
                      onDoubleClick={() => void openCell(index, column)}
                    >
                      <CellText cell={row?.cells[column]} />
                    </div>
                  ))}
                </div>
              );
            })}
          </div>
          {info.found === 0 && <div className={styles.none}>{t('Không có dòng nào khớp')}</div>}
        </div>
      </ContextMenu>
    </div>
  );
}

const NO_COLUMNS: string[] = [];

/** Đợi lâu mới hiện vòng quay, để bảng nhỏ không nháy. */
function Waiting() {
  return (
    <div className={styles.waiting}>
      <Spinner size={18} />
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

const LETTER = 7.2;

function widthsOf(columns: string[], sample: TableRow[]): number[] {
  return columns.map((name, index) => {
    const longest = sample.reduce(
      (most, row) => Math.max(most, row.cells[index]?.text.length ?? 0),
      name.length + 3,
    );
    return Math.round(Math.min(320, Math.max(64, longest * LETTER + 26)));
  });
}
