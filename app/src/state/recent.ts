import { recall, remember, useMemory } from './memory';
import { useTabs } from './tabs';
import { nodeOf } from './tree';

/** The item just worked with, to return to from the home page. */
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

/** Newest first. May still hold IDs of deleted items. */
export const useRecentItems = (): RecentItem[] => useMemory(KEY, NONE)[0];
