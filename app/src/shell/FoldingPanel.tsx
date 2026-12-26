import { type ReactNode, useCallback, useEffect, useRef } from 'react';
import { type GroupProps, Panel, type PanelImperativeHandle } from 'react-resizable-panels';
import { remember } from '@/state/memory';
import { SIZES, type Sized, sizeOf, useWheelResize } from './sizes';

interface Props {
  id: Sized;
  open: boolean;
  /** Người dùng kéo nhỏ quá mức thì coi như đóng khung. */
  onClose: () => void;
  min: number;
  max: number | string;
  children: ReactNode;
}

interface Sizing {
  /** Lấy cỡ đang có làm cỡ người dùng muốn. */
  keep: () => void;
  reset: () => void;
}
const panels = new Map<Sized, Sizing>();

/** Trả khung về cỡ lúc mới cài app. */
export const resetSize = (id: Sized): void => panels.get(id)?.reset();

/**
 * Chỉ nhớ cỡ do người dùng kéo. Cửa sổ nhỏ lại cũng ép khung nhỏ theo, và nhớ cả cỡ đó thì lúc cửa sổ
 * rộng ra khung không trở về như cũ được nữa.
 */
export const keepSizes: GroupProps['onLayoutChanged'] = (_, { isUserInteraction }) => {
  if (isUserInteraction) for (const { keep } of panels.values()) keep();
};

/** Khung bên cạnh, tính cỡ bằng pixel và nhớ cỡ cũ khi mở lại. */
export function FoldingPanel({ id, open, onClose, min, max, children }: Props) {
  const box = useRef<HTMLDivElement>(null);
  const panel = useRef<PanelImperativeHandle>(null);
  const keep = useCallback(() => {
    if (!open || !panel.current) return;
    const { inPixels } = panel.current.getSize();
    if (inPixels === 0) onClose();
    else if (inPixels >= min) remember(`size ${id}`, Math.round(inPixels), 'app');
  }, [id, open, min, onClose]);
  useWheelResize(box, panel, keep);
  useEffect(() => {
    const reset = () => {
      remember(`size ${id}`, null, 'app');
      panel.current?.resize(SIZES[id]);
    };
    panels.set(id, { keep, reset });
    return () => void panels.delete(id);
  }, [id, keep]);
  useEffect(() => {
    if (!open) return panel.current?.collapse();
    const fit = () => panel.current?.resize(sizeOf(id));
    fit();
    const group = box.current?.parentElement;
    if (!group) return;
    const observer = new ResizeObserver(fit);
    observer.observe(group);
    return () => observer.disconnect();
  }, [id, open]);
  return (
    <Panel
      id={id}
      elementRef={box}
      panelRef={panel}
      defaultSize={open ? sizeOf(id) : 0}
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
