import { type DragEvent, useState } from 'react';
import { ITEMS_DRAG } from '@/features/parts/dragTypes';
import { itemOfNode } from './choices';
import { attach } from './store';

const takes = (event: DragEvent) => event.dataTransfer.types.includes(ITEMS_DRAG);

/** Rows dragged from the tree are attached wherever they land in the panel. */
export function useItemDrop(done: () => void) {
  const [isDragging, setDragging] = useState(false);
  return {
    'data-dragging': isDragging || undefined,
    onDragOver: (event: DragEvent) => {
      if (!takes(event)) return;
      event.preventDefault();
      event.dataTransfer.dropEffect = event.dataTransfer.effectAllowed === 'move' ? 'move' : 'copy';
      setDragging(true);
    },
    onDragLeave: (event: DragEvent) => {
      if (!event.currentTarget.contains(event.relatedTarget as Node | null)) setDragging(false);
    },
    onDrop: (event: DragEvent) => {
      setDragging(false);
      if (!takes(event)) return;
      event.preventDefault();
      for (const id of JSON.parse(event.dataTransfer.getData(ITEMS_DRAG)) as string[]) {
        const item = itemOfNode(id);
        if (item) attach(item);
      }
      done();
    },
  };
}
