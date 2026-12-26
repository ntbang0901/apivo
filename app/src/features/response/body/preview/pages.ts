import { useEffect, useRef, useState } from 'react';

/** Đọc một danh sách rất dài theo từng trang, chỉ những trang đang được nhìn thấy. */
export function usePages<T>(
  key: string,
  size: number,
  load: (from: number, count: number) => Promise<T[]>,
): {
  at: (index: number) => T | undefined;
  /** `grew`: danh sách dài thêm, nên trang chưa đầy phải đọc lại. */
  want: (from: number, to: number, grew?: boolean) => void;
} {
  const pages = useRef(new Map<number, T[] | 'loading'>());
  const refreshing = useRef(new Set<number>());
  const latest = useRef(load);
  latest.current = load;
  const [, redraw] = useState(0);
  const known = useRef(key);
  if (known.current !== key) {
    known.current = key;
    pages.current = new Map();
    refreshing.current = new Set();
  }
  const mounted = useRef(true);
  useEffect(() => {
    mounted.current = true;
    return () => {
      mounted.current = false;
    };
  }, []);
  const want = (from: number, to: number, grew = false) => {
    const all = pages.current;
    for (let page = Math.floor(from / size); page <= Math.floor(to / size); page++) {
      const known = all.get(page);
      if (known) {
        // Trang đang nhìn phải bị bỏ đi sau cùng.
        all.delete(page);
        all.set(page, known);
      }
      const stale = grew && Array.isArray(known) && known.length < size;
      if (page < 0 || (known && !stale) || refreshing.current.has(page)) continue;
      // Trang đọc lại vẫn hiện bản cũ trong lúc chờ.
      if (!known) all.set(page, 'loading');
      refreshing.current.add(page);
      latest
        .current(page * size, size)
        .then(
          (items) => {
            all.set(page, items);
            if (mounted.current && pages.current === all) redraw((old) => old + 1);
          },
          // Cuộn lại tới đây thì thử lại.
          () => all.delete(page),
        )
        .finally(() => refreshing.current.delete(page));
    }
    for (const page of all.keys()) {
      if (all.size <= KEPT) break;
      if (all.get(page) !== 'loading') all.delete(page);
    }
  };
  return {
    at: (index) => {
      const page = pages.current.get(Math.floor(index / size));
      return page === 'loading' ? undefined : page?.[index % size];
    },
    want,
  };
}

const KEPT = 60;
