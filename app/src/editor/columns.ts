import type { CSSProperties } from 'react';
import { useMemory } from '@/state/memory';

/** The value column is wider than the others. */
const DEFAULTS: Record<number, number[]> = { 2: [1, 2.5], 3: [1, 1.02, 1.05], 4: [1, 1.5, 1, 1] };

interface Columns {
  widths: number[];
  setWidths: (widths: number[]) => void;
  /** Attach to the table; rows read it back through `var(--columns)`. */
  style: CSSProperties;
  /** Back to the initial widths. */
  reset: () => void;
}

/** Column widths, shared by every table with the same number of columns so nearby tables line up. */
export function useColumns(count: number): Columns {
  const initial = DEFAULTS[count] ?? DEFAULTS[3] ?? [];
  const [widths, setWidths] = useMemory<number[]>(`columns ${count}`, initial, 'app');
  const template = widths.map((width) => `minmax(0, ${width.toFixed(3)}fr)`).join(' ');
  const style = { '--columns': template } as CSSProperties;
  return { widths, setWidths, style, reset: () => setWidths(initial) };
}
