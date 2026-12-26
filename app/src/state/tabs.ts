import type {
  WorkspaceImperativeHandle,
  WorkspaceModel,
  WorkspaceNode,
} from 'react-resizable-panels';
import { normalizeWorkspaceModel } from 'react-resizable-panels';
import { create } from 'zustand';
import { docOf, forgetDoc, newRequest, openDoc, useDocs } from './docs';
import { hasUnsaved, isBlank, isDraft } from './drafts';
import { onEngine } from './events';
import { recall, remember } from './memory';
import { nodeOf } from './tree';

/** Nội dung của một tab. `type` chọn thành phần vẽ nó, `id` là thứ được mở. */
export interface TabData {
  type: string;
  id: string;
  /** Mở tạm: tab này bị thay khi mở thứ khác mà chưa sửa gì. */
  preview?: boolean;
}

export type TabsModel = WorkspaceModel<TabData>;
type Handle = WorkspaceImperativeHandle<TabData>;

export const EMPTY: TabsModel = { version: 1, root: { type: 'tabset', id: 'main', tabs: [] } };

const CLOSED_KEPT = 30;

export const useTabs = create<{
  model: TabsModel;
  /** Tab đang được làm việc. */
  active: TabData | null;
  closed: TabData[];
}>(() => ({ model: EMPTY, active: null, closed: [] }));

let handle: Handle | null = null;

export const tabKey = ({ type, id }: TabData): string => `${type}:${id}`;

let waiting: (() => void)[] = [];

export function attachTabs(next: Handle | null): void {
  handle = next;
  if (!next) return;
  followModel(next.getModel());
  for (const go of waiting) go();
  waiting = [];
}

/** Vừa mở workspace xong thì khung tab còn phải đợi trang vẽ ra. */
export const whenTabsReady = (): Promise<void> =>
  handle ? Promise.resolve() : new Promise((done) => waiting.push(done));

export function savedLayout(): TabsModel {
  const saved = normalizeWorkspaceModel<TabData>(recall('layout', EMPTY), {
    mapTab: (tab) => (isAlive(tab.data) ? tab : null),
  });
  return saved ?? EMPTY;
}

function isAlive({ type, id }: TabData): boolean {
  return type !== 'item' || Boolean(nodeOf(id) || docOf(id));
}

export function followModel(model: TabsModel): void {
  const active = activeOf(model);
  useTabs.setState({ model, active });
  remember('layout', model);
}

function activeOf(model: TabsModel): TabData | null {
  const id = handle?.getActiveTabsetId();
  const sets = tabsets(model.root);
  const set = sets.find((set) => set.id === id) ?? sets[0];
  return set?.tabs.find((tab) => tab.id === set.selectedId)?.data ?? set?.tabs[0]?.data ?? null;
}

type Tabset = Extract<WorkspaceNode<TabData>, { type: 'tabset' }>;

export function tabsets(node: WorkspaceNode<TabData>): Tabset[] {
  return node.type === 'tabset' ? [node] : node.children.flatMap(tabsets);
}

export function allTabs(model = useTabs.getState().model): TabData[] {
  return tabsets(model.root).flatMap((set) => set.tabs.map((tab) => tab.data));
}

interface OpenOptions {
  preview?: boolean;
  /** Mở sang khung bên phải. */
  beside?: boolean;
}

export function openTab(
  data: TabData,
  { preview = false, beside = false }: OpenOptions = {},
): void {
  if (!handle) return;
  const key = tabKey(data);
  const set = currentSet();
  const known = allTabs().find((tab) => tabKey(tab) === key);
  if (known) {
    if (!preview && known.preview) pinTab(known);
    handle.selectTab(key);
    return;
  }
  const old = preview
    ? set?.tabs.find(({ data }) => data.preview && !hasUnsaved(docOf(data.id)))
    : null;
  const index = old && set ? set.tabs.indexOf(old) : undefined;
  const target =
    beside && set ? { target: { tabsetId: set.id, region: 'right' as const } } : { index };
  handle.addTab(
    { id: key, data: preview ? { ...data, preview } : data },
    { select: true, ...target },
  );
  if (old) removeTab(old.data);
}

function currentSet(): Tabset | undefined {
  if (!handle) return undefined;
  const sets = tabsets(handle.getModel().root);
  const id = handle.getActiveTabsetId();
  return sets.find((set) => set.id === id) ?? sets[0];
}

/** ID của phần tử đang mở trong tab hiện tại. */
export function activeItem(): string | null {
  const { active } = useTabs.getState();
  return active?.type === 'item' ? active.id : null;
}

/** Tab mở tạm thành tab giữ lại. */
export function pinTab(tab: TabData): void {
  if (!tab.preview) return;
  const { preview: _, ...data } = tab;
  handle?.updateTab(tabKey(tab), { data });
}

export function openItem(id: string, options?: OpenOptions): void {
  void openDoc(id);
  openTab({ type: 'item', id }, options);
}

export function openNewRequest(...args: Parameters<typeof newRequest>): string {
  const id = newRequest(...args);
  openTab({ type: 'item', id });
  return id;
}

/** Đóng ngay, không hỏi. Hỏi lưu là việc của nơi gọi. */
export function removeTab(tab: TabData): void {
  handle?.closeTab(tabKey(tab));
  if (tab.type !== 'item') return;
  const open = docOf(tab.id);
  const isKept = isDraft(open) && !isBlank(open);
  if (open?.saved || isKept) {
    const { preview: _, ...data } = tab;
    useTabs.setState(({ closed }) => ({ closed: [...closed, data].slice(-CLOSED_KEPT) }));
  }
  if (!isKept) forgetDoc(tab.id);
}

export function reopenClosedTab(): void {
  const { closed } = useTabs.getState();
  const last = closed.findLastIndex(isAlive);
  const tab = closed[last];
  if (!tab) return;
  useTabs.setState({ closed: closed.slice(0, last) });
  if (tab.type === 'item') openItem(tab.id);
  else openTab(tab);
}

/**
 * Đổi thứ được mở trong một tab mà giữ nguyên chỗ, dùng khi request mới vừa được lưu. `false` khi
 * không có tab nào như vậy.
 */
export function replaceTab(tab: TabData, next: TabData): boolean {
  if (!handle) return false;
  const set = tabsets(handle.getModel().root).find((set) =>
    set.tabs.some(({ id }) => id === tabKey(tab)),
  );
  if (!set) return false;
  const index = set.tabs.findIndex(({ id }) => id === tabKey(tab));
  handle.addTab({ id: tabKey(next), data: next }, { tabsetId: set.id, index, select: true });
  handle.closeTab(tabKey(tab));
  return true;
}

/** Chuyển tab sang một khung mới ở cạnh khung hiện tại. */
export function splitTab(tab: TabData, region: 'right' | 'bottom'): void {
  const set = tabsets(useTabs.getState().model.root).find(({ tabs }) =>
    tabs.some(({ id }) => id === tabKey(tab)),
  );
  if (set) handle?.moveTab(tabKey(tab), { tabsetId: set.id, region });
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

onEngine('itemsChanged', ({ removed }) => {
  for (const tab of allTabs()) {
    if (tab.type === 'item' && removed.includes(tab.id) && !docOf(tab.id)?.dirty) {
      handle?.closeTab(tabKey(tab));
    }
  }
});

// Đã sửa thì không còn là mở tạm nữa.
useDocs.subscribe(({ docs }, { docs: before }) => {
  for (const tab of allTabs()) {
    if (!tab.preview) continue;
    const now = docs[tab.id];
    const old = before[tab.id];
    // Nháp lúc nào cũng khác file, vì nó chưa có file: chỉ tính là sửa khi chữ vừa đổi.
    if (hasUnsaved(now) || (isDraft(now) && old && old.doc !== now.doc)) pinTab(tab);
  }
});
