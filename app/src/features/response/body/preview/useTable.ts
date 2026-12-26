import { useEffect, useRef, useState } from 'react';
import type { TableRow, ViewOf } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { t } from '@/i18n';
import { toastError } from '@/ui/toast';
import { usePages } from './pages';

export interface Sort {
  column: number;
  descending: boolean;
}

interface Info {
  columns: string[];
  rows: number;
  found: number;
  /** Vài dòng đầu khi chưa lọc, để đoán bề ngang của từng cột. */
  sample: TableRow[];
}

const PAGE = 100;

/** Các dòng của bảng theo cách xếp và chữ đang lọc, việc nặng nằm cả ở phần ruột. */
export function useTable(view: ViewOf, filter: string, onReload: () => void) {
  const [info, setInfo] = useState<Info | null>(null);
  const [isTable, setIsTable] = useState(true);
  const [sort, setSort] = useState<Sort | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const [attempt, setAttempt] = useState(0);
  const reloaded = useRef(onReload);
  reloaded.current = onReload;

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
        setProblem(null);
        if (page) setInfo((old) => ({ ...page, sample: old?.sample ?? page.page }));
        reloaded.current();
      },
      (error) => !stale && setProblem(errorMessage(error)),
    );
    return () => {
      stale = true;
    };
  }, [key, attempt]);
  const pages = usePages(key, PAGE, async (from, count) => {
    const page = await call('response.table', { ...order, from, count });
    return page?.page ?? [];
  });

  /** Cả dòng với giá trị đầy đủ, vì trên bảng mỗi ô chỉ có phần đầu. */
  const readRow = async (index: number): Promise<string[] | null> => {
    try {
      // Dòng ở xa vừa được cuộn tới bằng phím thì trang của nó có thể chưa về.
      const row =
        pages.at(index) ??
        (await call('response.table', { ...order, from: index, count: 1 }))?.page[0];
      if (!row) return null;
      return await call('response.row', { view, index: row.index });
    } catch (error) {
      toastError(t('Chưa đọc được dòng này'), error);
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
