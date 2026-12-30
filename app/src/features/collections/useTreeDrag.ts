import { type DragEvent, useRef, useState } from 'react';
import { ITEMS_DRAG as DRAG } from '@/features/parts/dragTypes';
import { moveExamples } from '@/features/parts/examples';
import { HISTORY_DRAG, saveSends } from '@/features/parts/history';
import { isItem } from '@/state/tree';
import { copyInto, move } from './actions';
import type { Chosen } from './chosen';
import { placeDrafts } from './drafts';
import { type DropSide, dropSpot, type Nodes, type RootOrder, type Row } from './rows';
import { select, setOpen } from './view';

/** Holding the mouse over a closed folder this long opens it, to drop deeper. */
const OPEN_DELAY = 650;

interface Drop {
  key: string;
  side: DropSide;
  run: (event: DragEvent) => unknown;
}

interface Options {
  rowAt: (target: EventTarget | null) => Row | undefined;
  choose: (row: Row) => Chosen;
  nodes: Nodes;
  order: RootOrder;
}

/** Drag and drop in the tree: wherever the mouse is, report the drop position there. */
export function useTreeDrag({ rowAt, choose, nodes, order }: Options) {
  const [drop, setDrop] = useState<Drop | null>(null);
  const [dragging, setDragging] = useState<string[]>([]);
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
  // The drop can arrive before the next render, so the drop position must be readable at once.
  const latest = useRef<Drop | null>(null);
  const show = (next: Drop | null) => {
    const old = latest.current;
    latest.current = next;
    if (old?.key !== next?.key || old?.side !== next?.side) setDrop(next);
  };

  /** An empty `moving` means sends are being dragged in from History. */
  const targetOf = (row: Row, side: DropSide, moving: Chosen | null): Drop['run'] | null => {
    if (!moving) {
      const spot = dropSpot(row, side, [], nodes, order);
      // The browser only lets the dragged data be read at drop time.
      return (
        spot &&
        (({ dataTransfer }) => saveSends(JSON.parse(dataTransfer.getData(HISTORY_DRAG)), spot))
      );
    }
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
    return ({ altKey }) => (altKey ? copyInto(ids, spot) : move(ids, spot));
  };
  const dropAt = (element: Element, row: Row, y: number): Drop | null => {
    const { top, height } = element.getBoundingClientRect();
    const ratio = (y - top) / height;
    const takesIn = row.type === 'item' && !isItem(row.node.kind);
    const edge = ratio < 0.5 ? 'before' : 'after';
    const sides: DropSide[] =
      takesIn && ratio > 0.25 && ratio < 0.75 ? ['inside', edge] : [edge, 'inside'];
    for (const side of sides) {
      const run = targetOf(row, side, dragged.current);
      if (run) return { key: row.key, side, run };
    }
    return null;
  };
  const end = () => {
    openLater(undefined);
    show(null);
    setDragging([]);
    dragged.current = null;
  };

  return {
    drop,
    /** IDs of what is being dragged. */
    dragging,
    handlers: {
      onDragStart: (event: DragEvent) => {
        const row = rowAt(event.target);
        if (!row || row.type === 'empty' || row.type === 'drafts') return event.preventDefault();
        const chosen = choose(row);
        if (chosen.ids.length === 1) select([row.key]);
        dragged.current = chosen;
        // Dims after a tick: the browser takes the drag snapshot right now.
        requestAnimationFrame(() => dragged.current && setDragging(chosen.ids));
        event.dataTransfer.effectAllowed = row.type === 'item' ? 'copyMove' : 'move';
        event.dataTransfer.setData(DRAG, JSON.stringify(chosen.ids));
        event.dataTransfer.setData('text/plain', row.example?.name ?? row.node.name);
      },
      onDragOver: (event: DragEvent) => {
        const isHistory = event.dataTransfer.types.includes(HISTORY_DRAG);
        if (!isHistory && !dragged.current) return;
        const row = rowAt(event.target);
        openLater(row);
        const element = (event.target as Element).closest('[data-key]');
        const next = element && row ? dropAt(element, row, event.clientY) : null;
        show(next);
        if (!next) return;
        event.preventDefault();
        const isCopy = isHistory || (event.altKey && dragged.current?.type === 'item');
        event.dataTransfer.dropEffect = isCopy ? 'copy' : 'move';
      },
      onDragLeave: (event: DragEvent) => {
        if (!event.currentTarget.contains(event.relatedTarget as Node | null)) show(null);
      },
      onDragEnd: end,
      onDrop: (event: DragEvent) => {
        const { types } = event.dataTransfer;
        // Files dragged in from outside are the whole window's business.
        if (!types.includes(DRAG) && !types.includes(HISTORY_DRAG)) return;
        event.preventDefault();
        void latest.current?.run(event);
        end();
      },
    },
  };
}
