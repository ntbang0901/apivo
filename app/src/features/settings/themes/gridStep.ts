/** Ô sẽ tới khi bấm phím trong lưới có `columns` cột. `null` khi phím không dẫn đi đâu. */
export function gridStep(
  key: string,
  index: number,
  count: number,
  columns: number,
): number | null {
  if (key === 'ArrowRight') return (index + 1) % count;
  if (key === 'ArrowLeft') return (index - 1 + count) % count;
  if (key === 'Home') return 0;
  if (key === 'End') return count - 1;
  if (key !== 'ArrowUp' && key !== 'ArrowDown') return null;
  const to = index + (key === 'ArrowUp' ? -columns : columns);
  if (to >= 0 && to < count) return to;
  // Hàng cuối thiếu ô: đi xuống từ hàng trên vẫn tới được nó.
  const isAboveLast = Math.floor(index / columns) < Math.floor((count - 1) / columns);
  return key === 'ArrowDown' && isAboveLast ? count - 1 : index;
}
