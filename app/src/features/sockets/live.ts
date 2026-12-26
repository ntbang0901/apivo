import { create } from 'zustand';
import type { BarredView, Outgoing, SocketMessage, SocketView } from '@/engine/api';
import { call, currentWorkspace, whileHere } from '@/engine/client';
import { t } from '@/i18n';
import { keepApart } from '@/state/apart';
import { docOf } from '@/state/docs';
import { onEngine } from '@/state/events';
import { passGates } from '@/state/gates';
import { readOwn, writeOwn } from '@/state/own';
import { showSection } from '@/state/sections';
import { noteSend, outgoingOf } from '@/state/send';
import { useSession } from '@/state/session';
import { allTabs, keepTab, type TabData, useTabs } from '@/state/tabs';
import { toast, toastError } from '@/ui/toast';

/** Phiên của một tab. `view` trống khi mới đặt tên mà phần ruột chưa trả lời. */
export interface Live {
  session: string;
  view: SocketView;
  /** Tin vừa bị giữ lại vì két không cho tới máy này. */
  held?: { barred: BarredView; message: SocketMessage };
}

interface Sockets {
  /** Workspace mà những phiên này thuộc về. */
  workspace: string | null;
  tabs: Record<string, Live>;
}

export const useSockets = create<Sockets>(() => ({ workspace: null, tabs: {} }));

const apart = keepApart(useSockets.getState, (next) => useSockets.setState(next));

export const liveOf = (id: string): Live | undefined => useSockets.getState().tabs[id];

/** Đang nối, đã nối, hoặc đang đợi nối lại. */
export const isBusy = (live: Live | undefined): boolean =>
  live !== undefined && live.view.state !== 'closed';

export const isOpen = (live: Live | undefined): boolean => live?.view.state === 'open';

/** Tên phiên của từng tab được giữ riêng cho cửa sổ này, để tải lại trang vẫn thấy lại. */
const stored = (workspace: string) => `sockets ${workspace}`;

function put(id: string, live: Live | null, workspace = currentWorkspace()): void {
  apart(workspace, (sockets) => {
    const { [id]: _, ...tabs } = sockets.tabs;
    const next = live ? { ...tabs, [id]: live } : tabs;
    const names = Object.entries(next).map(([tab, { session }]) => [tab, session]);
    if (workspace) writeOwn(stored(workspace), JSON.stringify(Object.fromEntries(names)));
    return { ...sockets, tabs: next };
  });
}

const blank = (session: string, doc: SocketView['doc']): SocketView => ({
  session,
  doc,
  state: 'connecting',
  protocol: null,
  since: null,
  url: null,
  report: null,
  retry: null,
  closed: null,
  heartbeat: { pings: 0, last: null },
});

/** Đang hỏi người dùng trước khi nối, nên bấm lần nữa không mở thêm hộp thoại. */
const asking = new Set<string>();

/** Hỏi những gì phải hỏi. `null` khi người dùng đổi ý hoặc đã sang workspace khác. */
async function ready(id: string, message: SocketMessage): Promise<Outgoing | null> {
  const outgoing = outgoingOf(id);
  if (outgoing?.doc.kind !== 'websocket' || asking.has(id)) return null;
  const isHere = whileHere();
  asking.add(id);
  try {
    const passed = await passGates({ ...outgoing, doc: { ...outgoing.doc, message } });
    return passed && isHere() ? passed : null;
  } finally {
    asking.delete(id);
  }
}

/** Nối, hoặc nối lại theo những gì đang soạn. */
export async function connect(id: string): Promise<void> {
  const passed = await ready(id, { type: 'text', text: '' });
  const doc = docOf(id)?.doc;
  if (!passed || doc?.kind !== 'websocket') return;
  const { doc: _, ...place } = passed;
  const before = liveOf(id);
  const session = before?.session ?? crypto.randomUUID();
  const workspace = currentWorkspace();
  noteSend(session, id);
  const tab = allTabs().find((tab) => tab.type === 'item' && tab.id === id);
  if (tab?.preview) keepTab(tab);
  put(id, { session, view: blank(session, doc) });
  try {
    const view = await call('socket.connect', { session, doc, place });
    if (liveOf(id)?.session !== session) return;
    put(id, { session, view }, workspace);
    // Bị từ chối thì câu trả lời của server là thứ cần đọc.
    const refused = view.state === 'closed' && view.report?.state !== 'cancelled';
    showSection('socket', id, refused ? 'handshake' : 'messages');
  } catch (error) {
    put(id, before ?? null, workspace);
    toastError(t('Chưa nối được'), error);
  }
}

/** Gửi một tin trên phiên đang mở, chưa mở thì nối trước. */
export async function send(id: string, message: SocketMessage): Promise<void> {
  if (!isOpen(liveOf(id))) await connect(id);
  if (!isOpen(liveOf(id))) return;
  const passed = await ready(id, message);
  const live = liveOf(id);
  if (!passed || !live) return;
  const { doc: _, ...place } = passed;
  const workspace = currentWorkspace();
  try {
    const sent = await call('socket.send', { session: live.session, message, place });
    const now = liveOf(id);
    if (now?.session !== live.session) return;
    const { held: __, ...rest } = now;
    put(id, sent.barred ? { ...rest, held: { barred: sent.barred, message } } : rest, workspace);
    if (sent.seq !== null) showSection('socket', id, 'messages');
    if (sent.missing.length && sent.seq !== null) {
      const names = sent.missing.map((name) => `{{${name}}}`).join(', ');
      toast(t('Đã gửi, còn biến chưa có giá trị: {names}', { names }), { kind: 'error' });
    }
  } catch (error) {
    toastError(t('Chưa gửi được tin'), error);
  }
}

export function sendComposed(id: string): Promise<void> {
  const doc = docOf(id)?.doc;
  return doc?.kind === 'websocket' ? send(id, doc.message) : Promise.resolve();
}

export function dismissHeld(id: string): void {
  const live = liveOf(id);
  if (!live) return;
  const { held: _, ...rest } = live;
  put(id, rest);
}

async function ask(id: string, what: (session: string) => Promise<unknown>, failed: () => string) {
  const live = liveOf(id);
  if (!live) return;
  try {
    await what(live.session);
  } catch (error) {
    toastError(failed(), error);
  }
}

/** Đang nối dở hay đang đợi nối lại thì thôi nối. */
export const disconnect = (id: string, code?: number, reason?: string) =>
  ask(
    id,
    (session) =>
      call('socket.disconnect', {
        session,
        ...(code === undefined ? {} : { code }),
        ...(reason ? { reason } : {}),
      }),
    () => t('Chưa ngắt được'),
  );

export const retry = (id: string) =>
  ask(
    id,
    (session) => call('socket.retry', { session }),
    () => t('Chưa nối lại được'),
  );

export const ping = (id: string) =>
  ask(
    id,
    (session) => call('socket.ping', { session }),
    () => t('Chưa gửi ping được'),
  );

/** Tab đóng thì ngắt, và bỏ luôn những tin đã giữ. */
function release(id: string): void {
  void ask(
    id,
    (session) => call('socket.disconnect', { session, forget: true }),
    () => t('Chưa ngắt được'),
  );
  put(id, null);
}

/** Mục vừa được lưu nên mang ID mới. */
export function moved(from: string, to: string): void {
  const live = liveOf(from);
  if (!live) return;
  put(from, null);
  put(to, live);
  noteSend(live.session, to);
}

/** Đọc lại mọi phiên của workspace, sau khi mở hay tải lại cửa sổ. */
export async function restore(): Promise<void> {
  const workspace = currentWorkspace();
  if (!workspace) return;
  const names = JSON.parse(readOwn(stored(workspace)) ?? '{}') as Record<string, string>;
  if (useSockets.getState().workspace !== workspace) useSockets.setState({ workspace, tabs: {} });
  if (!Object.keys(names).length) return;
  const views = await call('socket.sessions').catch(() => null);
  if (!views) return;
  apart(workspace, (sockets) => {
    const tabs = { ...sockets.tabs };
    for (const [tab, session] of Object.entries(names)) {
      const view = views.find((view) => view.session === session);
      if (!view) continue;
      tabs[tab] = { ...tabs[tab], session, view };
      noteSend(session, tab);
    }
    return { ...sockets, tabs };
  });
}

const tabOf = (session: string) =>
  Object.entries(useSockets.getState().tabs).find(([, live]) => live.session === session);

/** Câu trả lời của server, địa chỉ và giờ nối chỉ có khi hỏi lại. */
async function refetch(session: string): Promise<void> {
  const workspace = currentWorkspace();
  const views = await call('socket.sessions').catch(() => []);
  const view = views.find((view) => view.session === session);
  const found = tabOf(session);
  if (view && found) put(found[0], { ...found[1], view }, workspace);
}

onEngine('socketChanged', ({ session, state, retry, closed, heartbeat }) => {
  const found = tabOf(session);
  if (!found) return;
  const [id, live] = found;
  const isSame = live.view.state === state;
  put(id, { ...live, view: { ...live.view, state, retry, closed, heartbeat } });
  if (!isSame && (state === 'open' || state === 'closed')) void refetch(session);
});

onEngine('resync', () => void restore());

useSession.subscribe(({ phase, workspace }, before) => {
  if (phase === 'open' && (before.phase !== 'open' || before.workspace?.id !== workspace?.id)) {
    void restore();
  }
});

const itemsOf = (tabs: TabData[]) => tabs.flatMap((tab) => (tab.type === 'item' ? [tab.id] : []));

useTabs.subscribe(({ model }, before) => {
  const { workspace, tabs } = useSockets.getState();
  // Đổi workspace cũng làm mọi tab biến đi; phần ruột tự ngắt những phiên đó.
  if (model === before.model || workspace !== currentWorkspace()) return;
  if (useSession.getState().phase !== 'open') return;
  const open = new Set(itemsOf(allTabs(model)));
  for (const id of itemsOf(allTabs(before.model))) {
    if (!open.has(id) && tabs[id]) release(id);
  }
});
