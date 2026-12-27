import { useEffect, useRef, useState } from 'react';

/** Đọc một danh sách rất dài theo từng trang, chỉ những trang đang được nhìn thấy. */
export function usePages<T>(
  key: string,
  size: number,
  load: (from: number, count: number) => Promise<T[]>,
  /** Đổi khi danh sách vừa dài thêm: trang chưa đầy phải đọc lại. */
  grown = 0,
): { at: (index: number) => T | undefined; want: (from: number, to: number) => void } {
  const pages = useRef(new Map<number, T[] | 'loading'>());
  const latest = useRef(load);
  latest.current = load;
  const [, redraw] = useState(0);
  const known = useRef(key);
  if (known.current !== key) {
    known.current = key;
    pages.current = new Map();
  }
  const mounted = useRef(true);
  useEffect(() => {
    mounted.current = true;
    return () => {
      mounted.current = false;
    };
  }, []);
  const longer = useRef(grown);
  if (longer.current !== grown) {
    longer.current = grown;
    for (const [page, items] of pages.current) {
      if (items !== 'loading' && items.length < size) pages.current.delete(page);
    }
  }
  const want = (from: number, to: number) => {
    const all = pages.current;
    for (let page = Math.floor(from / size); page <= Math.floor(to / size); page++) {
      const known = all.get(page);
      if (known) {
        // Trang đang nhìn phải bị bỏ đi sau cùng.
        all.delete(page);
        all.set(page, known);
      }
      if (page < 0 || known) continue;
      all.set(page, 'loading');
      latest.current(page * size, size).then(
        (items) => {
          all.set(page, items);
          if (mounted.current && pages.current === all) redraw((old) => old + 1);
        },
        // Cuộn lại tới đây thì thử lại.
        () => all.delete(page),
      );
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
