import { type ComponentProps, type DragEvent, useState } from 'react';
import type { Line } from './plan';

type DivProps = ComponentProps<'div'>;

/** Where it will drop: right above this row, or at the bottom when `key` is empty. */
interface Spot {
  key: string;
  before: string | null;
}

/** Drags a request or a whole folder stretch elsewhere in the list. */
export function useRowDrag(
  lines: Line[],
  idsOf: (line: Line) => string[],
  onMove: (ids: string[], before: string | null) => void,
): { rowProps: (line: Line) => DivProps; listProps: DivProps } {
  const [dragged, setDragged] = useState<string[] | null>(null);
  const [spot, setSpot] = useState<Spot | null>(null);
  const spotAt = (event: DragEvent): Spot | null => {
    const row =
      event.target instanceof Element ? event.target.closest<HTMLElement>('[data-index]') : null;
    if (!row) return { key: '', before: null };
    const index = Number(row.dataset.index);
    const { top, height } = row.getBoundingClientRect();
    const next = event.clientY > top + height / 2 ? lines[index + 1] : lines[index];
    return next ? { key: next.key, before: idsOf(next)[0] ?? null } : { key: '', before: null };
  };
  const end = () => {
    setDragged(null);
    setSpot(null);
  };
  return {
    rowProps: (line) => ({
      draggable: true,
      ...(spot?.key === line.key ? { 'data-drop': true } : {}),
      onDragStart: (event) => {
        event.dataTransfer.effectAllowed = 'move';
        // Firefox does not start a drag without any data.
        event.dataTransfer.setData('text/plain', '');
        setDragged(idsOf(line));
      },
    }),
    listProps: {
      ...(spot?.key === '' ? { 'data-drop-end': true } : {}),
      onDragOver: (event) => {
        if (!dragged) return;
        event.preventDefault();
        const next = spotAt(event);
        if (next?.key !== spot?.key) setSpot(next);
      },
      onDrop: (event) => {
        if (!dragged) return;
        event.preventDefault();
        const next = spotAt(event);
        if (next) onMove(dragged, next.before);
        end();
      },
      onDragEnd: end,
    } as DivProps,
  };
}
