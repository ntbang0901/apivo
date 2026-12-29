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
  /** Opens in the group on the right. */
  beside?: boolean;
  /** Stands right after this tab. */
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
  // The user only passed by rather than closing it, so it is not among recently closed.
  if (old) {
    handle.closeTab(old.id);
    letGo(old.data);
  }
  if (beside) goToTab(key);
}

/** ID of the item open in the current tab. */
export function activeItem(): string | null {
  const { active } = useTabs.getState();
  return active?.type === 'item' ? active.id : null;
}

/** ID of the item the current tab edits, even when the tab only shows one of its examples. */
export function editedItem(): string | null {
  const { active } = useTabs.getState();
  return active && itemOf(active);
}

function placeAfter(tab: TabData): { tabsetId?: string; index?: number } {
  const set = tabsetOf(tab);
  const index = (set?.tabs.findIndex(({ id }) => id === tabKey(tab)) ?? -1) + 1;
  return set ? { tabsetId: set.id, index } : {};
}

/** A temporary tab becomes a kept one. */
export function keepTab(tab: TabData): void {
  if (!tab.preview) return;
  const { preview: _, ...data } = tab;
  handle?.updateTab(tabKey(tab), { data });
}

/** Pins or unpins a tab. */
export function togglePin(tab: TabData): void {
  const { preview: _, pinned, ...data } = tab;
  handle?.updateTab(tabKey(tab), { data: pinned ? data : { ...data, pinned: true } });
}

export function openItem(id: string, options?: OpenOptions): void {
  void openDoc(id);
  openTab({ type: 'item', id }, options);
}

/** Opens a request's example to view and edit. */
export function openExample(id: string, options?: OpenOptions): void {
  void openOwner(id);
  openTab({ type: EXAMPLE, id }, options);
}

/** Opens an item with no place in the tree. */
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
 * Closes at once, without asking. Asking to save is the caller's job. `keepUnsaved` keeps unsaved text to
 * show when reopened.
 */
export function removeTab(tab: TabData, keepUnsaved = false): void {
  handle?.closeTab(tabKey(tab));
  if (letGo(tab, keepUnsaved)) rememberClosed(tab);
}

/** Closes the tab and drops its content, even a draft. */
export function discardTab(id: string): void {
  handle?.closeTab(tabKey({ type: 'item', id }));
  forgetDoc(id);
}

/** Sends with no answer yet when their tab closed. Left running, since the result still reaches history. */
const left = new Map<string, TabData>();

onEngine('receiving', ({ send, done }) => {
  const tab = left.get(send);
  if (!tab) return;
  left.delete(send);
  if (!done && !allTabs().some((other) => tabKey(other) === tabKey(tab))) {
    void call('request.stop', { send });
  }
});

/** Drops content read for a tab just closed. `false` when nothing is left to reopen. */
function letGo(tab: TabData, keepUnsaved = false): boolean {
  const open = openOf(tab);
  if (!open || isElsewhere(tab)) return true;
  // Nobody watches the incoming stream. A server never closing would hold the connection forever.
  const { sending, receiving } = useSends.getState();
  const send = sending[open.id]?.send;
  if (open.id in receiving) void stopSend(open.id);
  else if (send) left.set(send, tab);
  // A request with no place in the tree stays in Drafts, unless nothing was typed.
  const isKept = isDraft(open) ? !isUntouched(open) : keepUnsaved && hasUnsaved(open);
  if (!isKept) forgetDoc(open.id);
  return isKept || !isDraft(open);
}

/** Another tab still edits the same item, for example a request and one of its examples. */
export function isElsewhere(tab: TabData, except: TabData[] = [tab]): boolean {
  const item = itemOf(tab);
  const gone = new Set(except.map(tabKey));
  const others = allTabs(handle?.getModel()).filter((other) => !gone.has(tabKey(other)));
  return item !== null && others.some((other) => itemOf(other) === item);
}

/** Reopens a closed tab, by default the last closed. */
export function reopenClosedTab(tab = lastClosed()): void {
  if (!tab) return;
  forgetClosed(tab);
  if (tab.type === 'item') void openDoc(tab.id);
  if (tab.type === EXAMPLE) void openOwner(tab.id);
  openTab(tab);
}

/**
 * Changes what a tab shows while keeping its place, used when a new request was just saved. `false` when
 * there is no such tab.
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

// Once edited it is no longer temporary.
useDocs.subscribe(({ docs }, { docs: before }) => {
  for (const tab of allTabs()) {
    if (!tab.preview) continue;
    const item = itemOf(tab) ?? tab.id;
    const now = docs[item];
    const old = before[item];
    // A draft always differs from a file, having none: only count as edited when the text just changed.
    if (hasUnsaved(now) || (isDraft(now) && old && old.doc !== now.doc)) keepTab(tab);
  }
});

// Once sent the response is there; replacing the tab would lose it.
useSends.subscribe(({ sending }) => {
  for (const tab of allTabs()) {
    if (tab.preview && tab.type === 'item' && tab.id in sending) keepTab(tab);
  }
});
