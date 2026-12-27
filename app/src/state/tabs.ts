import type { Doc, RequestDoc } from '@/engine/api';
import { call } from '@/engine/client';
import { forgetClosed, lastClosed, rememberClosed } from './closedTabs';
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
import { stopSend, useSends } from './send';
import {
  allTabs,
  currentSet,
  goToTab,
  handle,
  selectTab,
  type TabData,
  tabKey,
  tabsetOf,
  useTabs,
} from './tabStore';

export * from './tabStore';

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

/** Những lần gửi chưa có gì về lúc tab của nó đóng. Vẫn để chạy, vì kết quả còn vào lịch sử. */
const left = new Map<string, TabData>();

onEngine('receiving', ({ send, done }) => {
  const tab = left.get(send);
  if (!tab) return;
  left.delete(send);
  if (!done && !allTabs().some((other) => tabKey(other) === tabKey(tab))) {
    void call('request.stop', { send });
  }
});

/** Bỏ nội dung đã đọc cho một tab vừa đóng. `false` khi không còn gì để mở lại. */
function letGo(tab: TabData, keepUnsaved = false): boolean {
  const open = openOf(tab);
  if (!open || isElsewhere(tab)) return true;
  // Không còn ai xem luồng đang về. Server không bao giờ đóng thì để nó chạy là giữ kết nối mãi.
  const { sending, receiving } = useSends.getState();
  const send = sending[open.id]?.send;
  if (open.id in receiving) void stopSend(open.id);
  else if (send) left.set(send, tab);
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
