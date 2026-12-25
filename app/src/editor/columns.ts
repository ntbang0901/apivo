import type { CSSProperties } from 'react';
import { useMemory } from '@/state/memory';

/** Cột giá trị rộng hơn các cột khác. */
const DEFAULTS: Record<number, number[]> = { 2: [1, 2.5], 3: [1, 1.5, 1], 4: [1, 1.5, 1, 1] };

interface Columns {
  widths: number[];
  setWidths: (widths: number[]) => void;
  /** Gắn vào bảng; các dòng đọc lại qua `var(--columns)`. */
  style: CSSProperties;
}

/** Độ rộng các cột, dùng chung cho mọi bảng có cùng số cột để các bảng nằm gần nhau thẳng hàng. */
export function useColumns(count: number): Columns {
  const initial = DEFAULTS[count] ?? DEFAULTS[3] ?? [];
  const [widths, setWidths] = useMemory<number[]>(`columns ${count}`, initial, 'app');
  const template = widths.map((width) => `minmax(0, ${width.toFixed(3)}fr)`).join(' ');
  return { widths, setWidths, style: { '--columns': template } as CSSProperties };
}
