/** The cell a key leads to in a grid of `columns` columns. `null` when it leads nowhere. */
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
  // A short last row: going down from the row above still reaches it.
  const isAboveLast = Math.floor(index / columns) < Math.floor((count - 1) / columns);
  return key === 'ArrowDown' && isAboveLast ? count - 1 : index;
}
