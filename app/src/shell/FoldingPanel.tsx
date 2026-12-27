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
  /** Bề rộng vẽ ra khi khác cỡ người dùng đã chọn, ví dụ cửa sổ đang chật. */
  size?: number;
  children: ReactNode;
}

interface Sizing {
  /** Lấy cỡ đang có làm cỡ người dùng muốn. */
  keep: () => void;
  reset: () => void;
  /** Đổi cỡ thêm `by` pixel, cho phím mũi tên trên nét kẻ. */
  nudge: (by: number) => void;
}
const panels = new Map<Sized, Sizing>();

/** Trả khung về cỡ lúc mới cài app. */
export const resetSize = (id: Sized): void => panels.get(id)?.reset();

export const nudgeSize = (id: Sized, by: number): void => panels.get(id)?.nudge(by);

/**
 * Chỉ nhớ cỡ do người dùng kéo. Cửa sổ nhỏ lại cũng ép khung nhỏ theo, và nhớ cả cỡ đó thì lúc cửa sổ
 * rộng ra khung không trở về như cũ được nữa.
 */
export const keepSizes: GroupProps['onLayoutChanged'] = (_, { isUserInteraction }) => {
  if (isUserInteraction) for (const { keep } of panels.values()) keep();
};

/** Khung bên cạnh, tính cỡ bằng pixel và nhớ cỡ cũ khi mở lại. */
export function FoldingPanel({ id, open, onClose, min, max, size, children }: Props) {
  const box = useRef<HTMLDivElement>(null);
  const panel = useRef<PanelImperativeHandle>(null);
  const keep = useCallback(() => {
    if (!open || !panel.current) return;
    // Thư viện đổi qua phần trăm nên cỡ thấp nhất có thể đọc ra hụt vài phần nghìn pixel.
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
    // Ngay sau `resize` thư viện còn đọc ra cỡ cũ, nên lấy cỡ đang vẽ và nhớ thẳng cỡ muốn tới.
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
