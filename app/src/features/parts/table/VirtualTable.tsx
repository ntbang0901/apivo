import { useVirtualizer } from '@tanstack/react-virtual';
import { Copy } from 'lucide-react';
import {
  type KeyboardEvent,
  type ReactNode,
  useCallback,
  useEffect,
  useId,
  useMemo,
  useRef,
  useState,
} from 'react';
import type { TableRow } from '@/engine/api';
import { formatNumber, t } from '@/i18n';
import { pressedKeys } from '@/shell/shortcuts';
import { useHeld, useHeldScroll } from '@/state/held';
import { Button } from '@/ui/Button';
import { copyText } from '@/ui/copy';
import { ContextMenu } from '@/ui/Menu';
import { Banner } from '@/ui/Notice';
import { Skeleton } from '@/ui/Skeleton';
import { SearchField } from '@/ui/TextField';
import { showValue } from './OpenedValue';
import { TableHead, TableLine } from './TableParts';
import { type TableSource, useTable } from './useTable';
import styles from './VirtualTable.module.css';

export type { TableSource } from './useTable';

const ROW = 28;
/** WebKit cannot scroll a box taller than about 33 million pixels. */
const MOST_ROWS = 1_000_000;
const TYPING = 150;

interface Props {
  source: TableSource;
  /** Changes when the source just got more rows. */
  grown?: number;
  /** Shown when the content is not tabular. */
  notTable?: ReactNode;
  /** A button at the end of the filter row. */
  tools?: ReactNode;
}

/** A very large table: only visible cells are drawn; sorting and filtering happen in the engine. */
export function VirtualTable({ source, grown = 0, notTable, tools }: Props) {
  const box = useRef<HTMLDivElement>(null);
  const [typed, setTyped] = useHeld('table filter', '', source.key);
  const [filter, setFilter] = useState(typed.trim());
  const [chosen, setChosen] = useHeld('table cell', FIRST, source.key);
  const scroll = useHeldScroll(`table ${source.key}`);
  const attach = useCallback(
    (element: HTMLDivElement | null) => {
      box.current = element;
      return scroll(element);
    },
    [scroll],
  );
  const { info, isTable, problem, retry, sort, turn, key, pages, readRow } = useTable(
    source,
    filter,
    grown,
    () => {
      box.current?.scrollTo({ top: 0 });
      setChosen((old) => ({ ...old, row: 0 }));
    },
  );
  const cellId = useId();
  useEffect(() => {
    const timer = setTimeout(() => setFilter(typed.trim()), TYPING);
    return () => clearTimeout(timer);
  }, [typed]);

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
  // biome-ignore lint/correctness/useExhaustiveDependencies: a width change means positions must be recomputed
  useEffect(() => cells.measure(), [widths]);
  const seen = rows.getVirtualItems();
  const [firstSeen, lastSeen] = [seen[0]?.index ?? 0, seen.at(-1)?.index ?? 0];
  // biome-ignore lint/correctness/useExhaustiveDependencies: `pages` changes every render
  useEffect(() => {
    if (count) pages.want(firstSeen, lastSeen);
  }, [firstSeen, lastSeen, count, key, grown]);

  if (!isTable) return notTable;
  const failure = problem !== null && (
    <Banner
      kind="error"
      actions={
        <Button size="sm" onClick={retry}>
          {t('Try again')}
        </Button>
      }
    >
      {problem}
    </Banner>
  );
  if (!info) return failure || <Skeleton />;

  const copyCell = async (at: number, column: number) => {
    const all = await readRow(at, source.row);
    if (all) await copyText(all[column] ?? '');
  };
  const copyRow = async (at: number) => {
    const all = await readRow(at, source.row);
    // Pasting into a spreadsheet puts each cell in one column.
    if (all) {
      await copyText(all.map((cell) => (cell ?? '').replace(/[\t\r\n]+/g, ' ')).join('\t'));
    }
  };
  const copyJson = async (at: number) => {
    const text = source.json && (await readRow(at, source.json));
    if (text) await copyText(text);
  };
  const openCell = async (at: number, column: number) => {
    const all = await readRow(at, source.row);
    if (all)
      await showValue(
        columns[column] || t('Column {number}', { number: column + 1 }),
        all[column] ?? 'NULL',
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
    else if (event.key === 'Enter' && !event.metaKey && !event.ctrlKey) void openCell(row, column);
    else {
      const copy = {
        'Mod+C': () => copyCell(row, column),
        'Mod+Shift+C': () => copyRow(row),
        'Mod+Alt+C': () => copyJson(row),
      }[pressedKeys(event) ?? ''];
      if (!copy) return;
      void copy();
    }
    event.preventDefault();
  };
  const gutter = 24 + String(info.rows).length * 8;
  return (
    <div className={styles.table}>
      {failure}
      <div className={styles.bar}>
        <SearchField
          label={t('Filter rows')}
          value={typed}
          onChange={setTyped}
          className={styles.search}
        />
        <span role="status" className={styles.count}>
          {info.found === info.rows
            ? t('{count} {count:row|rows}', { count: formatNumber(info.rows) })
            : t('{found} of {count} rows', {
                found: formatNumber(info.found),
                count: formatNumber(info.rows),
              })}
          {info.found > MOST_ROWS &&
            t(', showing the first {most} rows', { most: formatNumber(MOST_ROWS) })}
        </span>
        {tools && <span className={styles.tools}>{tools}</span>}
      </div>
      <ContextMenu
        items={(target) => {
          const cell = target.closest<HTMLElement>('[data-row]')?.dataset;
          // Opened by keyboard, the pointed place is the whole table, while the cell is the selected one.
          if (!cell && (target !== box.current || !count)) return [];
          const { row, column } = cell
            ? { row: Number(cell.row), column: Number(cell.column) }
            : chosen;
          setChosen({ row, column });
          return [
            {
              label: t('Copy cell'),
              icon: Copy,
              shortcut: 'Mod+C',
              onSelect: () => void copyCell(row, column),
            },
            {
              label: t('Copy row'),
              shortcut: 'Mod+Shift+C',
              onSelect: () => void copyRow(row),
            },
            source.json && {
              label: t('Copy row as JSON'),
              shortcut: 'Mod+Alt+C',
              onSelect: () => void copyJson(row),
            },
            '-',
            {
              label: t('View full cell'),
              shortcut: 'Enter',
              onSelect: () => void openCell(row, column),
            },
          ];
        }}
      >
        {/*
         * biome-ignore lint/a11y/useSemanticElements: a two-way virtual table cannot be built with table tags
         */}
        <div
          ref={attach}
          role="grid"
          tabIndex={0}
          aria-label={t('Table')}
          aria-rowcount={info.found + 1}
          aria-colcount={columns.length}
          aria-activedescendant={count ? `${cellId}-${chosen.row}-${chosen.column}` : undefined}
          className={styles.scroll}
          onKeyDown={keyDown}
          data-own-keys="Mod+Shift+C"
        >
          <div
            role="presentation"
            className={styles.space}
            style={{ width: cells.getTotalSize() + gutter, height: rows.getTotalSize() + ROW }}
          >
            <TableHead
              columns={columns}
              places={cells.getVirtualItems()}
              gutter={gutter}
              sort={sort}
              onTurn={turn}
            />
            {seen.map(({ index, start }) => (
              <TableLine
                key={index}
                row={pages.at(index)}
                index={index}
                top={start}
                places={cells.getVirtualItems()}
                gutter={gutter}
                chosen={chosen.row === index ? chosen.column : null}
                idPrefix={cellId}
                onChoose={(column) => setChosen({ row: index, column })}
                onOpen={(column) => void openCell(index, column)}
              />
            ))}
          </div>
          {info.found === 0 && (
            <div className={styles.none}>
              {info.rows ? t('No matching lines') : t('This table has no rows')}
            </div>
          )}
        </div>
      </ContextMenu>
    </div>
  );
}

const FIRST = { row: 0, column: 0 };
const NO_COLUMNS: string[] = [];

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
