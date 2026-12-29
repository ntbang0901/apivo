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

/** Moves the tab into a new group beside the current one. */
export function splitTab(tab: TabData, region: 'right' | 'bottom'): void {
  const set = tabsetOf(tab);
  if (!set) return;
  handle?.restoreTabset();
  handle?.moveTab(tabKey(tab), { tabsetId: set.id, region });
  goToTab(tabKey(tab));
}

/** Gathers every tab into one group, closing none. */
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
 * Splits as in `model`. Since then the user may have opened and closed more: open tabs stay open, closed ones
 * stay closed.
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

/** Maximizes the tab group being worked in, hiding the others. Calling again restores. */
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
