import { type ReactNode, useCallback, useEffect, useRef } from 'react';
import { Panel, type PanelImperativeHandle, type PanelSize } from 'react-resizable-panels';
import { recall, remember } from '@/state/memory';

interface Props {
  id: string;
  open: boolean;
  /** Người dùng kéo nhỏ quá mức thì coi như đóng khung. */
  onClose: () => void;
  size: number;
  min: number;
  max: number | string;
  children: ReactNode;
}

/** Khung bên cạnh, tính cỡ bằng pixel và nhớ cỡ cũ khi mở lại. */
export function FoldingPanel({ id, open, onClose, size, min, max, children }: Props) {
  const panel = useRef<PanelImperativeHandle>(null);
  const last = useRef(recall<number>(`size ${id}`, size, 'app'));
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
