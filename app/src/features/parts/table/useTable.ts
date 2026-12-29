import { useEffect, useRef, useState } from 'react';
import type { TableRow } from '@/engine/api';
import { errorMessage } from '@/engine/client';
import { t } from '@/i18n';
import { useHeld } from '@/state/held';
import { toastError } from '@/ui/toast';
import { usePages } from './pages';

export interface Sort {
  column: number;
  descending: boolean;
}

/** The sorting and filtering the engine must do before cutting pages. */
export interface Order {
  sort?: number;
  descending: boolean;
  filter: string;
}

export interface TableData {
  columns: string[];
  rows: number;
  found: number;
  page: TableRow[];
}

/** Where a table takes its rows. The heavy work is all in the engine. */
export interface TableSource {
  /** A change means read from the start again. */
  key: string;
  /** `null` when the content is not tabular. */
  load: (from: number, count: number, order: Order) => Promise<TableData | null>;
  /** Every cell of a row, whole; `null` means no value. */
  row: (index: number) => Promise<(string | null)[]>;
  /** The whole row as JSON, when cells are typed. */
  json?: (index: number) => Promise<string>;
}

type Info = Omit<TableData, 'page'> & {
  /** The first unfiltered rows, to estimate column widths. */
  sample: TableRow[];
};

const PAGE = 100;

/** `grown` changes when the source just got more rows. */
export function useTable(source: TableSource, filter: string, grown: number, onReload: () => void) {
  const [info, setInfo] = useHeld<Info | null>('table info', null, source.key);
  const [isTable, setIsTable] = useState(true);
  const [sort, setSort] = useHeld<Sort | null>('table sort', null, source.key);
  const [problem, setProblem] = useState<string | null>(null);
  const [attempt, setAttempt] = useState(0);
  const reloaded = useRef(onReload);
  reloaded.current = onReload;

  const order: Order = {
    filter,
    descending: sort?.descending ?? false,
    ...(sort ? { sort: sort.column } : {}),
  };
  const key = JSON.stringify([source.key, order]);
  const shown = useRef('');
  // biome-ignore lint/correctness/useExhaustiveDependencies: `key` is everything that was asked
  useEffect(() => {
    let stale = false;
    source.load(0, PAGE, order).then(
      (page) => {
        if (stale) return;
        setIsTable(page !== null);
        setProblem(null);
        if (page) {
          setInfo((old) => ({ ...page, sample: old?.sample.length ? old.sample : page.page }));
        }
        // When the table only grew, or was just rebuilt, the reader stays in place.
        if (shown.current && shown.current !== key) reloaded.current();
        shown.current = key;
      },
      (error) => !stale && setProblem(errorMessage(error)),
    );
    return () => {
      stale = true;
    };
  }, [key, grown, attempt]);
  const pages = usePages(
    key,
    PAGE,
    async (from, count) => (await source.load(from, count, order))?.page ?? [],
    grown,
  );

  /** The row's position in the table, with full values since cells only show the start. */
  const readRow = async <T>(at: number, read: (index: number) => Promise<T>): Promise<T | null> => {
    try {
      // A far row just scrolled to by keyboard may not have its page yet.
      const row = pages.at(at) ?? (await source.load(at, 1, order))?.page[0];
      return row ? await read(row.index) : null;
    } catch (error) {
      toastError(t("Couldn't read this row"), error);
      return null;
    }
  };
  /** Ascending, descending, then back to the original order. */
  const turn = (column: number) =>
    setSort((old) => {
      if (old?.column !== column) return { column, descending: false };
      return old.descending ? null : { column, descending: true };
    });
  const retry = () => setAttempt((old) => old + 1);
  return { info, isTable, problem, retry, sort, turn, key, pages, readRow };
}
