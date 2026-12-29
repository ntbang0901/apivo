import { type RefObject, useLayoutEffect, useRef, useState } from 'react';
import { fitting } from './fit';

interface Fit {
  /** The box limiting the room. */
  room: RefObject<HTMLDivElement | null>;
  /** A hidden row: one child per section, the last being the overflow button. */
  ruler: RefObject<HTMLDivElement | null>;
  shown: number[];
}

/** Measures which of `count` sections still fit on the row. */
export function useFit(count: number, current: number): Fit {
  const room = useRef<HTMLDivElement>(null);
  const ruler = useRef<HTMLDivElement>(null);
  const [fitted, setFitted] = useState('');
  const measure = () => {
    // Gaps between sections take room too, which `offsetWidth` does not count.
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
  // Only measures again when the number of sections or the open one changes. Width and text changes are
  // handled by the observer below, so typing does not remeasure this row.
  // biome-ignore lint/correctness/useExhaustiveDependencies: the latest value is read through `latest`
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
