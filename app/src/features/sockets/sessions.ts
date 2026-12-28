/** Giữ bảng phiên khớp với phần ruột, với các tab đang mở, và với workspace đang dùng. */

import { call, currentWorkspace } from '@/engine/client';
import { onEngine } from '@/state/events';
import { beforeLeaving } from '@/state/farewell';
import { readOwn } from '@/state/own';
import { noteSend, storesAfter } from '@/state/send';
import { useSession } from '@/state/session';
import { allTabs, type TabData, useTabs } from '@/state/tabs';
import { release } from './live';
import { changeTabs, liveOf, put, stored, useSockets, withView } from './store';

/** RFC 6455: một bên đang rời đi. */
const GOING_AWAY = 1001;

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
  changeTabs((now) => {
    const tabs = { ...now };
    for (const [tab, session] of Object.entries(names)) {
      const live = tabs[tab] ?? null;
      if (live && live.session !== session) continue;
      const view = views.find((view) => view.session === session);
      if (view) {
        tabs[tab] = withView(live ?? { session, view }, view);
        noteSend(session, tab);
      } else if (live?.view.url) {
        // Phần ruột đã khởi động lại nên kết nối này không còn. Phiên đang nối dở thì chưa có địa chỉ.
        delete tabs[tab];
      }
    }
    return tabs;
  }, workspace);
}

const tabOf = (session: string) =>
  Object.entries(useSockets.getState().tabs).find(([, live]) => live.session === session);

/** Câu trả lời của server, địa chỉ và giờ nối chỉ có khi hỏi lại. */
async function refetch(session: string): Promise<void> {
  const workspace = currentWorkspace();
  const views = await call('socket.sessions').catch(() => []);
  const view = views.find((view) => view.session === session);
  const found = tabOf(session);
  if (view && found) put(found[0], withView(found[1], view), workspace);
}

onEngine('socketChanged', ({ session, state, retry, closed, heartbeat, step }) => {
  const found = tabOf(session);
  if (!found) return;
  const [id, live] = found;
  if (step <= live.view.step) return;
  const { isClosing, ...rest } = live;
  const view = { ...live.view, state, retry, closed, heartbeat, step };
  put(id, { ...rest, view, ...(isClosing && state === 'open' && { isClosing }) });
  if (live.view.state !== state && (state === 'open' || state === 'closed')) void refetch(session);
});

onEngine('readingStore', ({ send, store, done }) => {
  const found = tabOf(send);
  if (!found) return;
  const [id, live] = found;
  put(id, { ...live, stores: storesAfter(live.stores ?? [], store, done) });
});

onEngine('resync', () => void restore());

useSession.subscribe(({ phase, workspace }, before) => {
  if (phase === 'open' && (before.phase !== 'open' || before.workspace?.id !== workspace?.id)) {
    void restore();
  }
});

/** Cửa sổ khác có thể còn mở workspace này, nên cửa sổ này phải tự ngắt những gì nó đã nối. */
beforeLeaving(async () => {
  const mine = Object.values(useSockets.getState().tabs);
  if (!mine.length) return;
  changeTabs(() => ({}));
  const leave = { forget: true, code: GOING_AWAY };
  await Promise.all(mine.map(({ session }) => call('socket.disconnect', { session, ...leave })));
});

const itemsOf = (tabs: TabData[]) => tabs.flatMap((tab) => (tab.type === 'item' ? [tab.id] : []));

useTabs.subscribe(({ model }, before) => {
  const { workspace, tabs } = useSockets.getState();
  // Đổi workspace cũng làm mọi tab biến đi; những phiên đó đã được ngắt trước khi rời.
  if (model === before.model || workspace !== currentWorkspace()) return;
  if (useSession.getState().phase !== 'open') return;
  const open = new Set(itemsOf(allTabs(model)));
  for (const id of itemsOf(allTabs(before.model))) {
    if (!open.has(id) && tabs[id]) release(id);
  }
});
