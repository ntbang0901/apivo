import { useEffect, useRef, useState } from 'react';

/** Work done within this many ms is not noticed by the user. */
export const BEFORE = 200;
/** A waiting indicator once shown stays at least this many ms, to avoid flashing. */
export const AT_LEAST = 300;

/**
 * `true` once `busy` has lasted longer than `before`, then held at least `hold` ms. For things overlaid on
 * content. Real content draws at once without waiting for this to go.
 */
export function useBusy(busy: boolean, hold = AT_LEAST, before = BEFORE): boolean {
  const [shown, setShown] = useState(false);
  const since = useRef(0);
  useEffect(() => {
    if (busy === shown) return;
    const wait = busy ? before : Math.max(0, since.current + hold - Date.now());
    const timer = setTimeout(() => {
      since.current = Date.now();
      setShown(busy);
    }, wait);
    return () => clearTimeout(timer);
  }, [busy, shown, hold, before]);
  return shown;
}

/**
 * Like `useBusy` but off as soon as done, for buttons and for things standing in for content: holding it
 * invites pressing something already done, or hides what just arrived.
 */
export function useSlow(busy: boolean): boolean {
  return useBusy(busy, 0) && busy;
}
