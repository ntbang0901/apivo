/** Remembers tabs about to close, so Undo puts them back with their half-typed text. */
import { forgetClosed } from '@/state/closedTabs';
import { docOf, followFile, type OpenDoc, openDoc, rewrite } from '@/state/docs';
import { EXAMPLE, openOf, openOwner } from '@/state/examples';
import { restoreModel } from '@/state/panes';
import {
  allTabs,
  handle,
  type TabData,
  type TabsModel,
  tabKey,
  tabsetOf,
  tabsets,
} from '@/state/tabs';

interface Closing {
  tab: TabData;
  set: string;
  index: number;
  isSelected: boolean;
  open: OpenDoc | undefined;
}

export interface Snapshot {
  model: TabsModel | undefined;
  tabs: Closing[];
}

/** Call before closing: afterwards text and position are gone. */
export function snapshot(tabs: TabData[]): Snapshot {
  const closing = tabs.flatMap((tab) => {
    const set = tabsetOf(tab);
    const index = set?.tabs.findIndex(({ id }) => id === tabKey(tab)) ?? -1;
    if (!set || index < 0) return [];
    const isSelected = set.selectedId === tabKey(tab);
    return [{ tab, set: set.id, index, isSelected, open: openOf(tab) }];
  });
  // Restoring left to right computes later tabs' positions right.
  return { model: handle?.getModel(), tabs: closing.toSorted((a, b) => a.index - b.index) };
}

/** Restores half-edited text. A version typed further since then is kept, not overwritten. */
async function restoreDoc(open: OpenDoc): Promise<void> {
  const now = docOf(open.id);
  if (now && (now.dirty || !now.saved)) return;
  rewrite(open);
  // The remembered version was based on the file then. If the file changed, merge, or report the difference.
  if (open.saved) await followFile(open.id);
}

export async function putBack({ model, tabs }: Snapshot): Promise<void> {
  for (const { open, tab } of tabs) {
    if (open) await restoreDoc(open);
    else if (tab.type === 'item') await openDoc(tab.id);
    if (tab.type === EXAMPLE) await openOwner(tab.id);
  }
  const opened = new Set(allTabs(handle?.getModel()).map(tabKey));
  const back = tabs.filter(({ tab }) => !opened.has(tabKey(tab)));
  const sets = handle ? tabsets(handle.getModel().root).map(({ id }) => id) : [];
  const isLost = back.some(({ set }) => !sets.includes(set));
  for (const { tab, set, index } of back) {
    const place = sets.includes(set) ? { tabsetId: set, index } : {};
    handle?.addTab({ id: tabKey(tab), data: tab }, place);
    forgetClosed(tab);
  }
  // If their group vanished with its last tab, rebuild the split of that time.
  if (isLost && model) restoreModel(model);
  for (const { tab, isSelected } of back) {
    if (isSelected) handle?.selectTab(tabKey(tab));
  }
}
