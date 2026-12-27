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
  /** Trang đang được đọc, và trong lúc đó danh sách có dài thêm không. */
  const reading = useRef(new Map<number, boolean>());
  const latest = useRef(load);
  latest.current = load;
  const [, redraw] = useState(0);
  const known = useRef(key);
  if (known.current !== key) {
    known.current = key;
    pages.current = new Map();
    reading.current = new Map();
  }
  const mounted = useRef(true);
  useEffect(() => {
    mounted.current = true;
    return () => {
      mounted.current = false;
    };
  }, []);
  const read = async (page: number) => {
    const [all, busy] = [pages.current, reading.current];
    // Trang đọc lại vẫn hiện bản cũ trong lúc chờ.
    if (!all.has(page)) all.set(page, 'loading');
    try {
      do {
        busy.set(page, false);
        const items = await latest.current(page * size, size);
        if (!mounted.current || pages.current !== all) return;
        all.set(page, items);
        redraw((old) => old + 1);
      } while (busy.get(page));
    } catch {
      // Cuộn lại tới đây thì thử lại.
      all.delete(page);
    } finally {
      busy.delete(page);
    }
  };
  const want = (from: number, to: number, grew = false) => {
    const all = pages.current;
    for (let page = Math.floor(from / size); page <= Math.floor(to / size); page++) {
      const known = all.get(page);
      if (known) {
        // Trang đang nhìn phải bị bỏ đi sau cùng.
        all.delete(page);
        all.set(page, known);
      }
      if (page < 0) continue;
      if (reading.current.has(page)) {
        if (grew) reading.current.set(page, true);
        continue;
      }
      const isShort = grew && Array.isArray(known) && known.length < size;
      if (!known || isShort) void read(page);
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
