import { type DragEvent, useRef, useState } from 'react';
import { copyInto, move } from './actions';
import type { Chosen } from './chosen';
import { placeDrafts } from './drafts';
import { moveExamples } from './examples';
import { type DropSide, dropSpot, type Nodes, type RootOrder, type Row } from './rows';
import { select, setOpen } from './view';

const DRAG = 'application/x-s1post-items';
/** Giữ chuột trên một thư mục đóng chừng này thì nó tự mở, để thả sâu hơn. */
const OPEN_DELAY = 650;

export interface Drop {
  key: string;
  side: DropSide;
  run: (isCopy: boolean) => unknown;
}

interface Options {
  rowAt: (target: EventTarget | null) => Row | undefined;
  choose: (row: Row) => Chosen;
  nodes: Nodes;
  order: RootOrder;
}

/** Kéo thả trong cây: chuột ở đâu thì báo chỗ sẽ thả ở đó. */
export function useTreeDrag({ rowAt, choose, nodes, order }: Options) {
  const [drop, setDrop] = useState<Drop | null>(null);
  const dragged = useRef<Chosen | null>(null);
  const waiting = useRef<{ key: string; timer: ReturnType<typeof setTimeout> } | null>(null);

  const openLater = (row: Row | undefined) => {
    if (waiting.current?.key === row?.key) return;
    if (waiting.current) clearTimeout(waiting.current.timer);
    waiting.current =
      row?.open === false
        ? { key: row.key, timer: setTimeout(() => setOpen([row.node.id], true), OPEN_DELAY) }
        : null;
  };
  // Thả chuột có thể tới trước khi lần vẽ sau kịp chạy, nên chỗ thả phải đọc được ngay.
  const latest = useRef<Drop | null>(null);
  const show = (next: Drop | null) => {
    const old = latest.current;
    latest.current = next;
    if (old?.key !== next?.key || old?.side !== next?.side) setDrop(next);
  };

  const targetOf = (row: Row, side: DropSide, moving: Chosen): Drop['run'] | null => {
    const { type, ids } = moving;
    if (type === 'example') {
      if (row.type !== 'example' || row.node.id !== moving.row.node.id || side === 'inside') {
        return null;
      }
      const index = row.node.examples.findIndex(({ id }) => id === row.example?.id);
      return () => moveExamples(row.node.id, ids, index + (side === 'after' ? 1 : 0));
    }
    const isDraft = type === 'draft';
    const spot = dropSpot(row, side, isDraft ? [] : ids, nodes, order);
    if (!spot) return null;
    if (isDraft) return () => placeDrafts(ids, spot);
    return (isCopy) => (isCopy ? copyInto(ids, spot) : move(ids, spot));
  };
  const dropAt = (element: Element, row: Row, y: number): Drop | null => {
    if (!dragged.current) return null;
    const { top, height } = element.getBoundingClientRect();
    const ratio = (y - top) / height;
    const isGroup = row.type === 'item' && row.node.kind !== 'request';
    const edge = ratio < 0.5 ? 'before' : 'after';
    const sides: DropSide[] =
      isGroup && ratio > 0.25 && ratio < 0.75 ? ['inside', edge] : [edge, 'inside'];
    for (const side of sides) {
      const run = targetOf(row, side, dragged.current);
      if (run) return { key: row.key, side, run };
    }
    return null;
  };
  const end = () => {
    openLater(undefined);
    show(null);
    dragged.current = null;
  };

  return {
    drop,
    handlers: {
      onDragStart: (event: DragEvent) => {
        const row = rowAt(event.target);
        if (!row || row.type === 'empty' || row.type === 'drafts') return event.preventDefault();
        const chosen = choose(row);
        if (chosen.ids.length === 1) select([row.key]);
        dragged.current = chosen;
        event.dataTransfer.effectAllowed = row.type === 'item' ? 'copyMove' : 'move';
        event.dataTransfer.setData(DRAG, JSON.stringify(chosen.ids));
        event.dataTransfer.setData('text/plain', row.example?.name ?? row.node.name);
      },
      onDragOver: (event: DragEvent) => {
        if (!event.dataTransfer.types.includes(DRAG)) return;
        const row = rowAt(event.target);
        openLater(row);
        const element = (event.target as Element).closest('[data-key]');
        const next = element && row ? dropAt(element, row, event.clientY) : null;
        show(next);
        if (!next) return;
        event.preventDefault();
        const isCopy = event.altKey && dragged.current?.type === 'item';
        event.dataTransfer.dropEffect = isCopy ? 'copy' : 'move';
      },
      onDragLeave: (event: DragEvent) => {
        if (!event.currentTarget.contains(event.relatedTarget as Node | null)) show(null);
      },
      onDragEnd: end,
      onDrop: (event: DragEvent) => {
        if (!event.dataTransfer.types.includes(DRAG)) return;
        event.preventDefault();
        void latest.current?.run(event.altKey);
        end();
      },
    },
  };
}
