import { recall, remember } from '@/state/memory';
import { activeItem, useTabs } from '@/state/tabs';
import { nodeOf } from '@/state/tree';

const KEY = 'palette recent';
const KEPT = 30;
const NONE: string[] = [];

/** Keys of what was just used, newest first, except the item currently in front. */
export function recentKeys(): string[] {
  const now = activeItem();
  return recall(KEY, NONE).filter((key) => key !== now);
}

export function noteUse(key: string): void {
  const old = recall(KEY, NONE);
  if (old[0] !== key) remember(KEY, [key, ...old.filter((one) => one !== key)].slice(0, KEPT));
}

// Opening from the tree or a tab counts as using too.
useTabs.subscribe(({ active }, { active: old }) => {
  if (active?.type === 'item' && active.id !== old?.id && nodeOf(active.id)) noteUse(active.id);
});
