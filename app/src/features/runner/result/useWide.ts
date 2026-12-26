import { type RefObject, useLayoutEffect, useState } from 'react';

/** Kéo cửa sổ quanh mức đó thì bố cục không nhảy qua nhảy lại. */
const SLACK = 40;

/** Khung này có rộng từ `width` điểm ảnh không. */
export function useWide(box: RefObject<HTMLElement | null>, width: number): boolean {
  const [isWide, setWide] = useState(true);
  useLayoutEffect(() => {
    const element = box.current;
    if (!element) return;
    const check = () => {
      const now = element.offsetWidth;
      // Tab đang ẩn thì đo ra 0.
      if (now) setWide((was) => now >= (was ? width - SLACK : width));
    };
    check();
    const observer = new ResizeObserver(check);
    observer.observe(element);
    return () => observer.disconnect();
  }, [box, width]);
  return isWide;
}
