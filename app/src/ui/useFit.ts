import { type RefObject, useLayoutEffect, useRef, useState } from 'react';
import { fitting } from './fit';

interface Fit {
  /** Khung giới hạn chỗ đứng. */
  room: RefObject<HTMLDivElement | null>;
  /** Một hàng ẩn: mỗi mục một phần tử con, phần tử cuối là nút gom. */
  ruler: RefObject<HTMLDivElement | null>;
  shown: number[];
}

/** Đo xem trong `count` mục, mục nào còn đứng được trên hàng. */
export function useFit(count: number, current: number): Fit {
  const room = useRef<HTMLDivElement>(null);
  const ruler = useRef<HTMLDivElement>(null);
  const [fitted, setFitted] = useState('');
  const measure = () => {
    // Khoảng cách giữa các mục cũng chiếm chỗ, mà `offsetWidth` không tính.
    const gap = ruler.current ? Number.parseFloat(getComputedStyle(ruler.current).columnGap) : 0;
    const widths = Array.from(
      ruler.current?.children ?? [],
      (one) => (one as HTMLElement).offsetWidth + (gap || 0),
    );
    const more = widths.pop() ?? 0;
    setFitted(fitting(widths, room.current?.clientWidth ?? 0, more, current).join());
  };
  const latest = useRef(measure);
  latest.current = measure;
  // Chỉ đo lại khi số mục hay mục đang mở đổi. Bề rộng và chữ đổi thì bộ quan sát bên dưới lo, nên
  // gõ phím không làm hàng này đo lại.
  // biome-ignore lint/correctness/useExhaustiveDependencies: giá trị mới nhất đọc qua `latest`
  useLayoutEffect(() => latest.current(), [count, current]);
  useLayoutEffect(() => {
    const observer = new ResizeObserver(() => latest.current());
    for (const element of [room.current, ruler.current]) if (element) observer.observe(element);
    return () => observer.disconnect();
  }, []);
  const shown = fitted
    ? fitted
        .split(',')
        .map(Number)
        .filter((index) => index < count)
    : [];
  return { room, ruler, shown };
}
