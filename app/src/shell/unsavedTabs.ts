import { useDocs } from '@/state/docs';
import { isUnfinished } from '@/state/drafts';
import { itemOf, openOf } from '@/state/examples';
import { allTabs, type TabData, useTabs } from '@/state/tabs';

/** Tab còn chữ người dùng phải quay lại: sửa dở, hoặc nháp có chữ. Sửa ví dụ là sửa request chứa nó. */
export function isUnsavedTab(tab: TabData): boolean {
  const open = openOf(tab);
  return open !== undefined && isUnfinished(open);
}

/** Request và ví dụ của nó cùng mở thì vẫn là một chỗ chưa lưu. */
export function useUnsavedCount(): number {
  const read = () => new Set(allTabs().filter(isUnsavedTab).map(itemOf)).size;
  useTabs(read);
  return useDocs(read);
}
