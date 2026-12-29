import { type PointerEvent, useRef, useState } from 'react';

interface Drag {
  from: number;
  /** Will be inserted before this row. */
  before: number;
}

/**
 * Drag the handle to reorder rows. A draggable row needs `data-row` and sits in the same frame as the handle.
 */
export function useReorder(onMove: (from: number, to: number) => void) {
  const [drag, setDrag] = useState<Drag | null>(null);
  const rows = useRef<DOMRect[]>([]);

  const handleProps = (index: number) => ({
    onPointerDown(event: PointerEvent<HTMLElement>) {
      if (event.button !== 0) return;
      event.preventDefault();
      event.currentTarget.setPointerCapture(event.pointerId);
      const all = event.currentTarget.closest('[data-rows]')?.querySelectorAll('[data-row]') ?? [];
      rows.current = [...all].map((row) => row.getBoundingClientRect());
      setDrag({ from: index, before: index });
    },
    onPointerMove({ clientY }: PointerEvent) {
      if (!drag) return;
      const found = rows.current.findIndex(({ top, height }) => clientY < top + height / 2);
      const before = found < 0 ? rows.current.length : found;
      if (before !== drag.before) setDrag({ ...drag, before });
    },
    onPointerUp() {
      if (!drag) return;
      setDrag(null);
      const to = drag.before > drag.from ? drag.before - 1 : drag.before;
      if (to !== drag.from) onMove(drag.from, to);
    },
    onPointerCancel: () => setDrag(null),
  });

  /** Where the line marking the drop position is drawn. */
  const dropMark = (index: number) => {
    if (!drag || drag.before === drag.from || drag.before === drag.from + 1) return undefined;
    if (drag.before === index) return 'before' as const;
    return drag.before === rows.current.length && index === rows.current.length - 1
      ? ('after' as const)
      : undefined;
  };

  return { dragging: drag?.from ?? null, handleProps, dropMark };
}
