import { create } from 'zustand';
import type { BarredView, SocketMessage, SocketView } from '@/engine/api';
import { currentWorkspace } from '@/engine/client';
import { keepApart } from '@/state/apart';
import { writeOwn } from '@/state/own';

/** One tab's session. */
export interface Live {
  session: string;
  view: SocketView;
  /** The answers filled when connecting, so later messages do not ask again. */
  answers?: Record<string, string>;
  /** The external secret stores still being waited for. */
  stores?: string[];
  /** The user agreed to send messages to a real environment on this connection. */
  isConfirmed?: boolean;
  /** Disconnect requested but the server has not answered the close. */
  isClosing?: boolean;
  /** A message just held back because the vault does not allow this host. */
  held?: { barred: BarredView; message: SocketMessage };
}

interface Sockets {
  /** The workspace these sessions belong to. */
  workspace: string | null;
  tabs: Record<string, Live>;
}

export const useSockets = create<Sockets>(() => ({ workspace: null, tabs: {} }));

const apart = keepApart(useSockets.getState, (next) => useSockets.setState(next));

export const liveOf = (id: string): Live | undefined => useSockets.getState().tabs[id];

/** Connecting, connected, or waiting to reconnect. */
export const isBusy = (live: Live | undefined): boolean =>
  live !== undefined && live.view.state !== 'closed';

export const isOpen = (live: Live | undefined): boolean => live?.view.state === 'open';

/** Each tab's session name is kept per window, so reloading the page still finds it. */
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
 * The just-read copy of a session. Events travel another way so may have arrived first: then only take from
 * the read what events do not carry.
 */
export function withView({ isClosing, ...live }: Live, view: SocketView): Live {
  const { state, retry, closed, heartbeat, step } = live.view;
  const next = step > view.step ? { ...view, state, retry, closed, heartbeat, step } : view;
  return { ...live, view: next, ...(isClosing && next.state === 'open' && { isClosing }) };
}
