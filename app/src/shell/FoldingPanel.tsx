import { type ReactNode, useCallback, useEffect, useRef } from 'react';
import { type GroupProps, Panel, type PanelImperativeHandle } from 'react-resizable-panels';
import { remember } from '@/state/memory';
import { SIZES, type Sized, sizeOf, useWheelResize } from './sizes';

interface Props {
  id: Sized;
  open: boolean;
  /** Dragged too small, the panel counts as closed. */
  onClose: () => void;
  min: number;
  max: number | string;
  /** The drawn width when it differs from the user's chosen size, for example in a tight window. */
  size?: number;
  children: ReactNode;
}

interface Sizing {
  /** Takes the current size as the size the user wants. */
  keep: () => void;
  reset: () => void;
  /** Resizes by `by` pixels, for arrow keys on the divider. */
  nudge: (by: number) => void;
}
const panels = new Map<Sized, Sizing>();

/** Puts the panel back to its size when the app was installed. */
export const resetSize = (id: Sized): void => panels.get(id)?.reset();

export const nudgeSize = (id: Sized, by: number): void => panels.get(id)?.nudge(by);

/**
 * Only remembers sizes the user dragged. A shrinking window also squeezes the panel, and remembering that
 * would keep it from coming back when the window grows.
 */
export const keepSizes: GroupProps['onLayoutChanged'] = (_, { isUserInteraction }) => {
  if (isUserInteraction) for (const { keep } of panels.values()) keep();
};

/** The side panel, sized in pixels and remembering the old size on reopening. */
export function FoldingPanel({ id, open, onClose, min, max, size, children }: Props) {
  const box = useRef<HTMLDivElement>(null);
  const panel = useRef<PanelImperativeHandle>(null);
  const keep = useCallback(() => {
    if (!open || !panel.current) return;
    // The library converts to percentages, so the minimum size can read a few thousandths of a pixel short.
    const inPixels = Math.round(panel.current.getSize().inPixels);
    if (inPixels === 0) onClose();
    else if (inPixels >= min) remember(`size ${id}`, inPixels, 'app');
  }, [id, open, min, onClose]);
  useWheelResize(box, panel, keep);
  useEffect(() => {
    const reset = () => {
      remember(`size ${id}`, null, 'app');
      panel.current?.resize(SIZES[id]);
    };
    // Right after `resize` the library still reads the old size, so take the drawn size and remember the
    // intended one directly.
    const nudge = (by: number) => {
      const drawn = id === 'drawer' ? box.current?.offsetHeight : box.current?.offsetWidth;
      const most = typeof max === 'number' ? max : Number.POSITIVE_INFINITY;
      const next = Math.min(most, Math.max(min, (drawn ?? min) + by));
      panel.current?.resize(next);
      remember(`size ${id}`, next, 'app');
    };
    panels.set(id, { keep, reset, nudge });
    return () => void panels.delete(id);
  }, [id, keep, min, max]);
  useEffect(() => {
    if (!open) return panel.current?.collapse();
    const fit = () => panel.current?.resize(size ?? sizeOf(id));
    fit();
    const group = box.current?.parentElement;
    if (!group) return;
    const observer = new ResizeObserver(fit);
    observer.observe(group);
    return () => observer.disconnect();
  }, [id, open, size]);
  return (
    <Panel
      id={id}
      elementRef={box}
      panelRef={panel}
      defaultSize={open ? (size ?? sizeOf(id)) : 0}
      minSize={min}
      maxSize={max}
      collapsible
      collapsedSize={0}
      disabled={!open}
      groupResizeBehavior="preserve-pixel-size"
    >
      {open && children}
    </Panel>
  );
}
