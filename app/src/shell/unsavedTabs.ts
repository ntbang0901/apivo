import { useDocs } from '@/state/docs';
import { isUnfinished } from '@/state/drafts';
import { itemOf, openOf } from '@/state/examples';
import { allTabs, type TabData, useTabs } from '@/state/tabs';

/**
 * A tab with text the user has to come back to: half edited, or a draft with text. Editing an example is
 * editing the request holding it.
 */
export function isUnsavedTab(tab: TabData): boolean {
  const open = openOf(tab);
  return open !== undefined && isUnfinished(open);
}

/** A request and its example both open are still one unsaved place. */
export function useUnsavedCount(): number {
  const read = () => new Set(allTabs().filter(isUnsavedTab).map(itemOf)).size;
  useTabs(read);
  return useDocs(read);
}
