/**
 * Chỗ đang đọc và lịch sử hoàn tác của những khung soạn đã gỡ khỏi trang. Mỗi mục giữ cả chữ của khung,
 * nên đếm cả dung lượng chứ không chỉ số mục.
 */
import type { EditorSelection, Text } from '@codemirror/state';
import type { DecorationSet, EditorView } from '@codemirror/view';
import { allTabs, useTabs } from '@/state/tabs';

export interface Saved {
  doc: Text;
  selection: EditorSelection;
  /** Giữ nguyên giá trị chứ không qua JSON: JSON bỏ mất những bước không đổi chữ. */
  history: unknown;
  folds: DecorationSet;
  scroll: ReturnType<EditorView['scrollSnapshot']>;
}

const KEPT = 60;
/** Số ký tự của mọi mục cộng lại. */
const KEPT_LENGTH = 8 * 1024 * 1024;
/** Chữ dài hơn thế này không đáng giữ cho một tab đã đóng. */
const LARGE = 1024 * 1024;

const saved = new Map<string, Saved>();

export const savedState = (key: string): Saved | undefined => saved.get(key);

export function saveState(key: string, state: Saved): void {
  saved.delete(key);
  saved.set(key, state);
  let total = 0;
  for (const { doc } of saved.values()) total += doc.length;
  // Mục vừa ghi đứng cuối nên còn lại, dù một mình nó đã vượt mức.
  for (const [oldest, { doc }] of saved) {
    if (saved.size <= 1 || (saved.size <= KEPT && total <= KEPT_LENGTH)) break;
    saved.delete(oldest);
    total -= doc.length;
  }
}

useTabs.subscribe(({ model }, { model: before }) => {
  if (model === before) return;
  const open = new Set(allTabs(model).map((tab) => tab.id));
  const closed = allTabs(before).filter((tab) => !open.has(tab.id));
  if (!closed.length) return;
  // Khung còn trên trang chỉ cất chữ của nó sau lượt vẽ này.
  setTimeout(() => {
    for (const [key, { doc }] of saved) {
      if (doc.length > LARGE && closed.some(({ id }) => key.split(' ').includes(id)))
        saved.delete(key);
    }
  });
});
