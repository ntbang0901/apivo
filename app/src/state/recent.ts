import { recall, remember, useMemory } from './memory';
import { useTabs } from './tabs';
import { nodeOf } from './tree';

/** Phần tử vừa làm việc cùng, để quay lại ngay từ trang chủ. */
export interface RecentItem {
  id: string;
  at: number;
}

const KEY = 'recentItems';
const KEPT = 20;
const NONE: RecentItem[] = [];

useTabs.subscribe(({ active }, before) => {
  if (active?.type !== 'item' || active.id === before.active?.id || !nodeOf(active.id)) return;
  const { id } = active;
  const others = recall(KEY, NONE).filter((item) => item.id !== id);
  remember(KEY, [{ id, at: Date.now() }, ...others].slice(0, KEPT));
});

/** Mới nhất đứng trước. Có thể còn ID của phần tử đã bị xóa. */
export const useRecentItems = (): RecentItem[] => useMemory(KEY, NONE)[0];
