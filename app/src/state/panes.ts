import { normalizeWorkspaceModel } from 'react-resizable-panels';
import {
  allTabs,
  currentSet,
  EMPTY,
  followModel,
  goToTab,
  handle,
  type TabData,
  type TabsModel,
  tabKey,
  tabsetOf,
  tabsets,
} from './tabStore';

/** Chuyển tab sang một khung mới ở cạnh khung hiện tại. */
export function splitTab(tab: TabData, region: 'right' | 'bottom'): void {
  const set = tabsetOf(tab);
  if (!set) return;
  handle?.restoreTabset();
  handle?.moveTab(tabKey(tab), { tabsetId: set.id, region });
  goToTab(tabKey(tab));
}

/** Dồn mọi tab về một khung, không đóng tab nào. */
export function joinPanes(): void {
  if (!handle) return;
  const sets = tabsets(handle.getModel().root);
  const selectedId = currentSet()?.selectedId;
  const tabs = sets.flatMap((set) => set.tabs);
  restoreModel({
    version: 1,
    root: { type: 'tabset', id: 'main', tabs, ...(selectedId ? { selectedId } : {}) },
  });
}

/**
 * Chia khung như trong `model`. Từ lúc đó tới giờ người dùng có thể đã mở và đóng thêm: tab đang mở vẫn
 * mở, tab đã đóng vẫn đóng.
 */
export function restoreModel(model: TabsModel): void {
  if (!handle) return;
  const open = new Map(allTabs(handle.getModel()).map((tab) => [tabKey(tab), tab]));
  const next = normalizeWorkspaceModel<TabData>(model, {
    mapTab: (tab) => {
      const data = open.get(tab.id);
      open.delete(tab.id);
      return data ? { ...tab, data } : null;
    },
  });
  handle.setModel(next ?? EMPTY);
  for (const [id, data] of open) handle.addTab({ id, data }, { select: true });
  followModel(handle.getModel());
}

/** Phóng to khung tab đang làm việc, che các khung khác. Gọi lần nữa thì trả lại. */
export function togglePaneSize(): void {
  const set = currentSet();
  if (!handle || !set) return;
  if (handle.getModel().maximizedTabsetId) handle.restoreTabset();
  else handle.maximizeTabset(set.id);
}

export function selectNeighbour(step: 1 | -1): void {
  const set = currentSet();
  if (!set || set.tabs.length < 2) return;
  const index = set.tabs.findIndex((tab) => tab.id === set.selectedId);
  const next = set.tabs.at((index + step) % set.tabs.length);
  if (next) handle?.selectTab(next.id);
}

export function selectAt(index: number): void {
  const tab = currentSet()?.tabs.at(index);
  if (tab) handle?.selectTab(tab.id);
}
