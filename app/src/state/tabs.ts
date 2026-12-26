import type {
  WorkspaceImperativeHandle,
  WorkspaceModel,
  WorkspaceNode,
} from 'react-resizable-panels';
import { normalizeWorkspaceModel } from 'react-resizable-panels';
import { create } from 'zustand';
import type { Doc, RequestDoc } from '@/engine/api';
import { forgetClosed, isAlive, lastClosed, rememberClosed } from './closedTabs';
import {
  addDraft,
  type DraftOptions,
  docOf,
  forgetDoc,
  newRequest,
  openDoc,
  useDocs,
} from './docs';
import { hasUnsaved, isDraft, isUntouched } from './drafts';
import { onEngine } from './events';
import { EXAMPLE, itemOf, openOf, openOwner } from './examples';
import { recall, remember } from './memory';
import { useSends } from './send';

/** Nội dung của một tab. `type` chọn thành phần vẽ nó, `id` là thứ được mở. */
export interface TabData {
  type: string;
  id: string;
  /** Mở tạm: tab này bị thay khi mở thứ khác mà chưa sửa gì. */
  preview?: boolean;
  /** Đứng đầu hàng, thu gọn, và không bị đóng cùng cả loạt. */
  pinned?: boolean;
}

export type TabsModel = WorkspaceModel<TabData>;
type Handle = WorkspaceImperativeHandle<TabData>;

export const EMPTY: TabsModel = { version: 1, root: { type: 'tabset', id: 'main', tabs: [] } };

export const useTabs = create<{
  model: TabsModel;
  /** Tab đang được làm việc. */
  active: TabData | null;
  /** Mọi tab, cái vừa xem đứng đầu. */
  recent: string[];
}>(() => ({ model: EMPTY, active: null, recent: [] }));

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

export function followModel(model: TabsModel): void {
  if (keepPinnedFirst(model)) return;
  const active = activeOf(model);
  const keys = allTabs(model).map(tabKey);
  useTabs.setState(({ recent }) => ({
    model,
    active,
    recent: [
      ...new Set([
        ...(active ? [tabKey(active)] : []),
        ...recent.filter((key) => keys.includes(key)),
        ...keys,
      ]),
    ],
  }));
  remember('layout', model);
}

/** Người dùng vừa chạm vào một khung khác, dù chưa đổi tab nào. */
export function followFocus(): void {
  if (handle && handle.getActiveTabsetId() !== undefined) {
    const active = activeOf(handle.getModel());
    if (active !== useTabs.getState().active) followModel(handle.getModel());
  }
}

/** Kéo thả đặt được tab thường lên trước tab ghim. Sửa lại rồi báo `true`, vì sẽ có lượt sau. */
function keepPinnedFirst(model: TabsModel): boolean {
  for (const { id, tabs } of tabsets(model.root)) {
    const index = tabs.findIndex((tab) => !tab.data.pinned);
    const late = index < 0 ? undefined : tabs.slice(index).find((tab) => tab.data.pinned);
    if (!late || !handle) continue;
    handle.moveTab(late.id, { tabsetId: id, index });
    return true;
  }
  return false;
}

function activeOf(model: TabsModel): TabData | null {
  const id = handle?.getActiveTabsetId();
  const sets = tabsets(model.root);
  const set = sets.find((set) => set.id === id) ?? sets[0];
  return set?.tabs.find((tab) => tab.id === set.selectedId)?.data ?? set?.tabs[0]?.data ?? null;
}

export type Tabset = Extract<WorkspaceNode<TabData>, { type: 'tabset' }>;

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
  /** Đứng ngay sau tab này. */
  after?: TabData;
}

export function openTab(
  data: TabData,
  { preview = false, beside = false, after }: OpenOptions = {},
): void {
  if (!handle) return;
  const key = tabKey(data);
  const set = currentSet();
  const known = allTabs().find((tab) => tabKey(tab) === key);
  if (known) {
    if (!preview && known.preview) keepTab(known);
    selectTab(key);
    return;
  }
  if (beside) handle.restoreTabset();
  const old = preview
    ? set?.tabs.find(({ data }) => data.preview && !hasUnsaved(openOf(data)))
    : null;
  const place = old && set ? { index: set.tabs.indexOf(old) } : after ? placeAfter(after) : {};
  const target = beside && set ? { target: { tabsetId: set.id, region: 'right' as const } } : place;
  handle.addTab(
    { id: key, data: preview ? { ...data, preview } : data },
    { select: true, ...target },
  );
  // Người dùng chỉ lướt qua chứ không đóng nó, nên không kể vào những tab vừa đóng.
  if (old) {
    handle.closeTab(old.id);
    letGo(old.data);
  }
  if (beside) goToTab(key);
}

/** Tab nằm ở khung đang bị che thì phải mở khung đó ra. */
function selectTab(key: string): void {
  if (!handle) return;
  const { root, maximizedTabsetId } = handle.getModel();
  const set = tabsets(root).find(({ tabs }) => tabs.some(({ id }) => id === key));
  if (maximizedTabsetId && set?.id !== maximizedTabsetId) handle.restoreTabset();
  handle.selectTab(key);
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

/** ID của phần tử mà tab hiện tại đang sửa, kể cả khi tab chỉ hiện một ví dụ của nó. */
export function editedItem(): string | null {
  const { active } = useTabs.getState();
  return active && itemOf(active);
}

export const tabsetOf = (tab: TabData): Tabset | undefined =>
  tabsets((handle?.getModel() ?? useTabs.getState().model).root).find(({ tabs }) =>
    tabs.some(({ id }) => id === tabKey(tab)),
  );

function placeAfter(tab: TabData): { tabsetId?: string; index?: number } {
  const set = tabsetOf(tab);
  const index = (set?.tabs.findIndex(({ id }) => id === tabKey(tab)) ?? -1) + 1;
  return set ? { tabsetId: set.id, index } : {};
}

/** Tab mở tạm thành tab giữ lại. */
export function keepTab(tab: TabData): void {
  if (!tab.preview) return;
  const { preview: _, ...data } = tab;
  handle?.updateTab(tabKey(tab), { data });
}

/** Ghim tab, hoặc bỏ ghim. */
export function togglePin(tab: TabData): void {
  const { preview: _, pinned, ...data } = tab;
  handle?.updateTab(tabKey(tab), { data: pinned ? data : { ...data, pinned: true } });
}

export function openItem(id: string, options?: OpenOptions): void {
  void openDoc(id);
  openTab({ type: 'item', id }, options);
}

/** Mở một ví dụ của request để xem và sửa. */
export function openExample(id: string, options?: OpenOptions): void {
  void openOwner(id);
  openTab({ type: EXAMPLE, id }, options);
}

/** Mở một mục chưa có chỗ trong cây. */
export function newDraft(
  doc: Doc,
  parent: string | null = null,
  options?: OpenOptions & DraftOptions,
): string {
  const id = addDraft(doc, parent, options);
  openTab({ type: 'item', id }, options);
  return id;
}

export function openNewRequest(
  request?: Partial<RequestDoc>,
  parent: string | null = null,
  options?: OpenOptions,
): string {
  const id = newRequest(request, parent);
  openTab({ type: 'item', id }, options);
  return id;
}

/**
 * Đóng ngay, không hỏi. Hỏi lưu là việc của nơi gọi. `keepUnsaved` giữ lại những gì chưa lưu, để mở
 * lại tab là thấy tiếp.
 */
export function removeTab(tab: TabData, keepUnsaved = false): void {
  handle?.closeTab(tabKey(tab));
  if (letGo(tab, keepUnsaved)) rememberClosed(tab);
}

/** Đóng tab và bỏ luôn nội dung của nó, kể cả khi đó là nháp. */
export function discardTab(id: string): void {
  handle?.closeTab(tabKey({ type: 'item', id }));
  forgetDoc(id);
}

/** Bỏ nội dung đã đọc cho một tab vừa đóng. `false` khi không còn gì để mở lại. */
function letGo(tab: TabData, keepUnsaved = false): boolean {
  const open = openOf(tab);
  if (!open || isElsewhere(tab)) return true;
  // Request chưa có chỗ trong cây thì vẫn nằm trong Nháp, trừ khi chưa ai gõ gì.
  const isKept = isDraft(open) ? !isUntouched(open) : keepUnsaved && hasUnsaved(open);
  if (!isKept) forgetDoc(open.id);
  return isKept || !isDraft(open);
}

/** Còn tab khác đang sửa cùng phần tử, ví dụ request và một ví dụ của nó. */
export function isElsewhere(tab: TabData, except: TabData[] = [tab]): boolean {
  const item = itemOf(tab);
  const gone = new Set(except.map(tabKey));
  const others = allTabs(handle?.getModel()).filter((other) => !gone.has(tabKey(other)));
  return item !== null && others.some((other) => itemOf(other) === item);
}

/** Mở lại tab đã đóng, mặc định là tab vừa đóng sau cùng. */
export function reopenClosedTab(tab = lastClosed()): void {
  if (!tab) return;
  forgetClosed(tab);
  if (tab.type === 'item') void openDoc(tab.id);
  if (tab.type === EXAMPLE) void openOwner(tab.id);
  openTab(tab);
}

/**
 * Đổi thứ được mở trong một tab mà giữ nguyên chỗ, dùng khi request mới vừa được lưu. `false` khi
 * không có tab nào như vậy.
 */
export function replaceTab(tab: TabData, next: TabData): boolean {
  const set = tabsetOf(tab);
  if (!handle || !set) return false;
  const index = set.tabs.findIndex(({ id }) => id === tabKey(tab));
  const data = set.tabs[index]?.data.pinned ? { ...next, pinned: true } : next;
  handle.addTab({ id: tabKey(next), data }, { tabsetId: set.id, index, select: true });
  handle.closeTab(tabKey(tab));
  return true;
}

/** Chuyển tab sang một khung mới ở cạnh khung hiện tại. */
export function splitTab(tab: TabData, region: 'right' | 'bottom'): void {
  const set = tabsetOf(tab);
  if (!set) return;
  handle?.restoreTabset();
  handle?.moveTab(tabKey(tab), { tabsetId: set.id, region });
  goToTab(tabKey(tab));
}

/** Tới một tab ở bất cứ khung nào, và làm việc tiếp ở khung đó. */
export function goToTab(key: string): void {
  selectTab(key);
  requestAnimationFrame(() => {
    document.querySelector<HTMLElement>(`[data-tab-id="${CSS.escape(key)}"]`)?.focus();
    followFocus();
  });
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

onEngine('itemsChanged', ({ removed }) => {
  for (const tab of allTabs()) {
    const item = itemOf(tab);
    if (item && removed.includes(item) && !docOf(item)?.dirty) {
      handle?.closeTab(tabKey(tab));
    }
  }
});

// Đã sửa thì không còn là mở tạm nữa.
useDocs.subscribe(({ docs }, { docs: before }) => {
  for (const tab of allTabs()) {
    if (!tab.preview) continue;
    const item = itemOf(tab) ?? tab.id;
    const now = docs[item];
    const old = before[item];
    // Nháp lúc nào cũng khác file, vì nó chưa có file: chỉ tính là sửa khi chữ vừa đổi.
    if (hasUnsaved(now) || (isDraft(now) && old && old.doc !== now.doc)) keepTab(tab);
  }
});

// Đã gửi thì response đang nằm ở đó, thay tab là mất.
useSends.subscribe(({ sending }) => {
  for (const tab of allTabs()) {
    if (tab.preview && tab.type === 'item' && tab.id in sending) keepTab(tab);
  }
});
