import type { RefObject } from 'react';
import { useEffect } from 'react';
import type { PanelImperativeHandle } from 'react-resizable-panels';
import { recall } from '@/state/memory';

/** Sizes when the app was installed, in pixels. */
export const SIZES = { sidebar: 279, drawer: 240, 'side-panel': 340 } as const;
export type Sized = keyof typeof SIZES;

/** Each panel's limits, also in pixels. */
export const LIMITS: Record<Sized, { min: number; max: number }> = {
  sidebar: { min: 200, max: 420 },
  drawer: { min: 110, max: Number.POSITIVE_INFINITY },
  'side-panel': { min: 240, max: 520 },
};

/** The size the user chose, clamped: old versions allowed narrower and wider panels. */
export function sizeOf(id: Sized): number {
  const { min, max } = LIMITS[id];
  return Math.min(max, Math.max(min, recall<number>(`size ${id}`, SIZES[id], 'app')));
}

const STEP = 0.5;

/**
 * Holding Alt and scrolling grows or shrinks the panel under the pointer. `onDone` runs after each resize.
 */
export function useWheelResize(
  box: RefObject<HTMLElement | null>,
  panel: RefObject<PanelImperativeHandle | null>,
  onDone?: () => void,
): void {
  useEffect(() => {
    const element = box.current;
    if (!element) return;
    const resize = (event: WheelEvent) => {
      const { altKey, deltaX, deltaY } = event;
      if (!altKey || !panel.current) return;
      event.preventDefault();
      // The innermost panel takes it first, then the containing one does not.
      event.stopPropagation();
      const { inPixels } = panel.current.getSize();
      panel.current.resize(Math.max(0, inPixels - (deltaY || deltaX) * STEP));
      onDone?.();
    };
    element.addEventListener('wheel', resize, { passive: false });
    return () => element.removeEventListener('wheel', resize);
  });
}
