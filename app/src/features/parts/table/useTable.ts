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

/** Cách xếp và lọc mà phần ruột phải làm trước khi cắt trang. */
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

/** Nơi một bảng lấy dòng. Việc nặng nằm cả ở phần ruột. */
export interface TableSource {
  /** Đổi là đọc lại từ đầu. */
  key: string;
  /** `null` khi nội dung không có dạng bảng. */
  load: (from: number, count: number, order: Order) => Promise<TableData | null>;
  /** Mọi ô của một dòng, nguyên vẹn; `null` là không có giá trị. */
  row: (index: number) => Promise<(string | null)[]>;
  /** Cả dòng viết bằng JSON, khi các ô có kiểu. */
  json?: (index: number) => Promise<string>;
}

type Info = Omit<TableData, 'page'> & {
  /** Vài dòng đầu khi chưa lọc, để đoán bề ngang của từng cột. */
  sample: TableRow[];
};

const PAGE = 100;

/** `grown` đổi khi nguồn vừa có thêm dòng. */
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
  // biome-ignore lint/correctness/useExhaustiveDependencies: `key` là toàn bộ những gì đã hỏi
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

  /** Dòng đang đứng thứ mấy trên bảng, với giá trị đầy đủ vì trên bảng mỗi ô chỉ có phần đầu. */
  const readRow = async <T>(at: number, read: (index: number) => Promise<T>): Promise<T | null> => {
    try {
      // Dòng ở xa vừa được cuộn tới bằng phím thì trang của nó có thể chưa về.
      const row = pages.at(at) ?? (await source.load(at, 1, order))?.page[0];
      return row ? await read(row.index) : null;
    } catch (error) {
      toastError(t("Couldn't read this row"), error);
      return null;
    }
  };
  /** Tăng dần, giảm dần, rồi về thứ tự gốc. */
  const turn = (column: number) =>
    setSort((old) => {
      if (old?.column !== column) return { column, descending: false };
      return old.descending ? null : { column, descending: true };
    });
  const retry = () => setAttempt((old) => old + 1);
  return { info, isTable, problem, retry, sort, turn, key, pages, readRow };
}
