import { useEffect, useRef, useState } from 'react';
import type { TableRow, ViewOf } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { toastError } from '@/ui/toast';
import { usePages } from './pages';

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

/** Các dòng của bảng theo cách xếp và chữ đang lọc, việc nặng nằm cả ở phần ruột. */
export function useTable(view: ViewOf, filter: string, onReload: () => void) {
  const [info, setInfo] = useState<Info | null>(null);
  const [isTable, setIsTable] = useState(true);
  const [sort, setSort] = useState<Sort | null>(null);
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
        if (page) setInfo({ ...page, sample: page.page });
        reloaded.current();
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

  /** Cả dòng với giá trị đầy đủ, vì trên bảng mỗi ô chỉ có phần đầu. */
  const readRow = async (index: number): Promise<string[] | null> => {
    const row = pages.at(index);
    if (!row) return null;
    try {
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
  return { info, isTable, sort, turn, key, pages, readRow };
}
