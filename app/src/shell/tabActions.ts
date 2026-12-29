import { t } from '@/i18n';
import { docOf, revertDoc, rewrite } from '@/state/docs';
import { shownName } from '@/state/drafts';
import { openOf } from '@/state/examples';
import { splitTab } from '@/state/panes';
import {
  allTabs,
  newDraft,
  openItem,
  openNewRequest,
  type TabData,
  tabKey,
  tabsetOf,
  togglePin,
  useTabs,
} from '@/state/tabs';
import { isItem, nodeOf } from '@/state/tree';
import { toast } from '@/ui/toast';
import { closeTabs } from './closing';

/** Tabs in the same group. Other groups are another matter; do not close over there. */
const siblings = (tab: TabData): TabData[] => tabsetOf(tab)?.tabs.map(({ data }) => data) ?? [];

/** Pinned means keep, so closing in bulk leaves them. */
const loose = (tabs: TabData[]) => tabs.filter(({ pinned }) => !pinned);

export const othersOf = (tab: TabData): TabData[] =>
  loose(siblings(tab).filter((other) => tabKey(other) !== tabKey(tab)));

export function rightOf(tab: TabData): TabData[] {
  const tabs = siblings(tab);
  return loose(tabs.slice(tabs.findIndex((other) => tabKey(other) === tabKey(tab)) + 1));
}

export const savedTabs = (): TabData[] =>
  loose(allTabs()).filter((tab) => {
    const open = openOf(tab);
    return !open || (open.saved !== null && !open.dirty);
  });

export const closableTabs = (): TabData[] => loose(allTabs());

export const isItemTab = ({ type, id }: TabData): boolean =>
  type === 'item' && isItem(docOf(id)?.doc.kind);

/** An unsaved copy of an item, including half edits. */
function duplicateTab(tab: TabData): void {
  const open = docOf(tab.id);
  if (!open || !isItem(open.doc.kind)) return;
  const name = t('{name} (copy)', { name: shownName(open) }).trim();
  const parent = open.saved ? (nodeOf(tab.id)?.parent ?? null) : open.parent;
  if (open.doc.kind !== 'request') {
    newDraft({ ...open.doc, name }, parent, { after: tab });
    return;
  }
  const { kind: _, ...request } = open.doc;
  openNewRequest({ ...request, name }, parent, { after: tab });
}

/** Discards unsaved changes, with a way back. */
export async function dropChanges(id: string): Promise<void> {
  const open = docOf(id);
  if (!open?.saved) return;
  await revertDoc(id);
  const undo = () => {
    // The file may just have changed, so compare with the newest known version.
    rewrite({ ...open, saved: docOf(id)?.saved ?? open.saved });
    openItem(id);
  };
  toast(t('Unsaved changes discarded'), { action: { label: t('Undo'), run: undo } });
}

/** Commands acting on the tab being worked in. */
export const onActive = (work: (tab: TabData) => unknown) => () => {
  const { active } = useTabs.getState();
  return active ? work(active) : undefined;
};

export const tabWork = {
  close: (tab: TabData) => closeTabs([tab]),
  closeNow: (tab: TabData) => closeTabs([tab], false),
  closeOthers: (tab: TabData) => closeTabs(othersOf(tab)),
  closeRight: (tab: TabData) => closeTabs(rightOf(tab)),
  closeSaved: () => closeTabs(savedTabs()),
  closeAll: () => closeTabs(closableTabs()),
  duplicate: duplicateTab,
  pin: togglePin,
  splitRight: (tab: TabData) => splitTab(tab, 'right'),
  splitDown: (tab: TabData) => splitTab(tab, 'bottom'),
};
