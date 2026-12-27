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

/** Các tab trong cùng khung. Khung khác là việc khác, đừng đóng nhầm sang đó. */
const siblings = (tab: TabData): TabData[] => tabsetOf(tab)?.tabs.map(({ data }) => data) ?? [];

/** Đã ghim là muốn giữ, nên đóng cả loạt không đụng tới. */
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

/** Bản sao chưa lưu của một mục, kể cả những gì đang sửa dở. */
function duplicateTab(tab: TabData): void {
  const open = docOf(tab.id);
  if (!open || !isItem(open.doc.kind)) return;
  const name = t('{name} (bản sao)', { name: shownName(open) }).trim();
  const parent = open.saved ? (nodeOf(tab.id)?.parent ?? null) : open.parent;
  if (open.doc.kind !== 'request') {
    newDraft({ ...open.doc, name }, parent, { after: tab });
    return;
  }
  const { kind: _, ...request } = open.doc;
  openNewRequest({ ...request, name }, parent, { after: tab });
}

/** Bỏ những gì chưa lưu, có đường quay lại. */
export async function dropChanges(id: string): Promise<void> {
  const open = docOf(id);
  if (!open?.saved) return;
  await revertDoc(id);
  const undo = () => {
    // File có thể vừa đổi, nên so với bản mới nhất đang biết.
    rewrite({ ...open, saved: docOf(id)?.saved ?? open.saved });
    openItem(id);
  };
  toast(t('Đã bỏ thay đổi chưa lưu'), { action: { label: t('Hoàn tác'), run: undo } });
}

/** Lệnh dùng cho tab đang làm việc. */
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
