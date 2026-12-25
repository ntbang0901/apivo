import { type ReactNode, useCallback, useEffect, useRef } from 'react';
import { Panel, type PanelImperativeHandle, type PanelSize } from 'react-resizable-panels';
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

const panels = new Map<Sized, PanelImperativeHandle>();

/** Trả khung về cỡ lúc mới cài app. */
export const resetSize = (id: Sized): void => panels.get(id)?.resize(SIZES[id]);

/** Khung bên cạnh, tính cỡ bằng pixel và nhớ cỡ cũ khi mở lại. */
export function FoldingPanel({ id, open, onClose, min, max, children }: Props) {
  const box = useRef<HTMLDivElement>(null);
  const panel = useRef<PanelImperativeHandle>(null);
  const last = useRef(sizeOf(id));
  useWheelResize(box, panel);
  useEffect(() => {
    const handle = panel.current;
    if (handle) panels.set(id, handle);
    return () => void panels.delete(id);
  }, [id]);
  useEffect(() => {
    if (open) panel.current?.resize(last.current);
    else panel.current?.collapse();
  }, [open]);
  const follow = useCallback(
    ({ inPixels }: PanelSize, _id: unknown, before: PanelSize | undefined) => {
      if (!open || !before) return;
      if (inPixels === 0 && before.inPixels > 0) return onClose();
      if (inPixels < min) return;
      last.current = Math.round(inPixels);
      remember(`size ${id}`, last.current, 'app');
    },
    [id, open, min, onClose],
  );
  return (
    <Panel
      id={id}
      elementRef={box}
      panelRef={panel}
      defaultSize={open ? last.current : 0}
      minSize={min}
      maxSize={max}
      collapsible
      collapsedSize={0}
      disabled={!open}
      groupResizeBehavior="preserve-pixel-size"
      onResize={follow}
    >
      {open && children}
    </Panel>
  );
}
