import { create } from 'zustand';
import { openTab } from '@/state/tabs';

/**
 * The place just asked to open in the raw file editor. `turn` lets asking for the same line again still jump
 * there.
 */
export const useFilePlace = create<{ path: string | null; line: number | null; turn: number }>(
  () => ({ path: null, line: null, turn: 0 }),
);

/** Opens the raw file editor for a workspace file, at line `line` if known. */
export function openFile(path: string, line: number | null = null): void {
  useFilePlace.setState(({ turn }) => ({ path, line, turn: turn + 1 }));
  openTab({ type: 'file', id: path });
}
