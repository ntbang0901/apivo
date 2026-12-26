import { create } from 'zustand';
import { openTab } from '@/state/tabs';

/** Chỗ vừa được nhờ mở trong khung sửa file thô. `turn` để hỏi lại cùng một dòng vẫn nhảy tới. */
export const useFilePlace = create<{ path: string | null; line: number | null; turn: number }>(
  () => ({ path: null, line: null, turn: 0 }),
);

/** Mở khung sửa file thô cho một file trong workspace, ở dòng `line` nếu biết. */
export function openFile(path: string, line: number | null = null): void {
  useFilePlace.setState(({ turn }) => ({ path, line, turn: turn + 1 }));
  openTab({ type: 'file', id: path });
}
