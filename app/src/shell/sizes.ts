import type { RefObject } from 'react';
import { useEffect } from 'react';
import type { PanelImperativeHandle } from 'react-resizable-panels';
import { recall } from '@/state/memory';

/** Cỡ lúc mới cài app, tính bằng pixel. */
export const SIZES = { sidebar: 270, drawer: 240, 'side-panel': 340 } as const;
export type Sized = keyof typeof SIZES;

export const sizeOf = (id: Sized): number => recall<number>(`size ${id}`, SIZES[id], 'app');

const STEP = 0.5;

/** Giữ Alt và lăn chuột thì khung dưới con trỏ to ra hay nhỏ lại. `onDone` chạy sau mỗi lần đổi cỡ. */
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
      // Khung trong cùng nhận trước, khung chứa nó thì thôi.
      event.stopPropagation();
      const { inPixels } = panel.current.getSize();
      panel.current.resize(Math.max(0, inPixels - (deltaY || deltaX) * STEP));
      onDone?.();
    };
    element.addEventListener('wheel', resize, { passive: false });
    return () => element.removeEventListener('wheel', resize);
  });
}
