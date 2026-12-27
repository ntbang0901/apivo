import { useDocs } from '@/state/docs';
import { isUnfinished } from '@/state/drafts';
import { openOf } from '@/state/examples';
import { allTabs, type TabData, useTabs } from '@/state/tabs';

/** Tab của một mục còn chữ người dùng phải quay lại: sửa dở, hoặc nháp có chữ. */
export function isUnsavedTab(tab: TabData): boolean {
  const open = openOf(tab);
  return tab.type === 'item' && open !== undefined && isUnfinished(open);
}

export function useUnsavedCount(): number {
  const read = () => allTabs().filter(isUnsavedTab).length;
  useTabs(read);
  return useDocs(read);
}
