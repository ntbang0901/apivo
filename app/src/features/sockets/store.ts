import { create } from 'zustand';
import type { BarredView, SocketMessage, SocketView } from '@/engine/api';
import { currentWorkspace } from '@/engine/client';
import { keepApart } from '@/state/apart';
import { writeOwn } from '@/state/own';

/** Phiên của một tab. */
export interface Live {
  session: string;
  view: SocketView;
  /** Câu trả lời đã điền lúc nối, để mỗi tin gửi sau đó không hỏi lại. */
  answers?: Record<string, string>;
  /** The external secret stores still being waited for. */
  stores?: string[];
  /** The user agreed to send messages to a real environment on this connection. */
  isConfirmed?: boolean;
  /** Đã xin ngắt mà server chưa chào lại. */
  isClosing?: boolean;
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
export const stored = (workspace: string) => `sockets ${workspace}`;

export function changeTabs(
  change: (tabs: Record<string, Live>) => Record<string, Live>,
  workspace = currentWorkspace(),
): void {
  apart(workspace, (sockets) => {
    const tabs = change(sockets.tabs);
    const names = Object.entries(tabs).map(([tab, { session }]) => [tab, session]);
    if (workspace) writeOwn(stored(workspace), JSON.stringify(Object.fromEntries(names)));
    return { ...sockets, tabs };
  });
}

export const put = (id: string, live: Live | null, workspace = currentWorkspace()): void =>
  changeTabs(({ [id]: _, ...tabs }) => (live ? { ...tabs, [id]: live } : tabs), workspace);

/**
 * Bản vừa đọc được của một phiên. Sự kiện đi đường khác nên có thể đã tới trước: khi đó chỉ lấy ở bản
 * đọc những gì sự kiện không mang.
 */
export function withView({ isClosing, ...live }: Live, view: SocketView): Live {
  const { state, retry, closed, heartbeat, step } = live.view;
  const next = step > view.step ? { ...view, state, retry, closed, heartbeat, step } : view;
  return { ...live, view: next, ...(isClosing && next.state === 'open' && { isClosing }) };
}
