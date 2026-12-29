import { type RefObject, useLayoutEffect, useState } from 'react';

/** Dragging the window around this point does not make the layout jump back and forth. */
const SLACK = 40;

/** Whether this pane is `width` pixels wide or more. */
export function useWide(box: RefObject<HTMLElement | null>, width: number): boolean {
  const [isWide, setWide] = useState(true);
  useLayoutEffect(() => {
    const element = box.current;
    if (!element) return;
    const check = () => {
      const now = element.offsetWidth;
      // A hidden tab measures 0.
      if (now) setWide((was) => now >= (was ? width - SLACK : width));
    };
    check();
    const observer = new ResizeObserver(check);
    observer.observe(element);
    return () => observer.disconnect();
  }, [box, width]);
  return isWide;
}
