import { create } from 'zustand';
import { useHistoryStamp } from '@/features/parts/historyStamp';
import { onEngine } from '@/state/events';

/** Tăng mỗi khi file trong workspace đổi. */
const useEdits = create<{ at: number }>(() => ({ at: 0 }));
const bump = () => useEdits.setState(({ at }) => ({ at: at + 1 }));

let watching = false;

export function watchChanges(): void {
  if (watching) return;
  watching = true;
  onEngine('itemsChanged', bump);
  onEngine('workspaceChanged', bump);
  window.addEventListener('focus', bump);
}

/** Đổi khi lịch sử có thể đã khác, để đọc lại. */
export function useStamp(): string {
  const edits = useEdits((state) => state.at);
  const moved = useHistoryStamp((state) => state.at);
  return `${edits} ${moved}`;
}
