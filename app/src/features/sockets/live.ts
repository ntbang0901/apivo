import type { Outgoing, SocketMessage, SocketView, WebSocketDoc } from '@/engine/api';
import { call, currentWorkspace, whileHere } from '@/engine/client';
import { t } from '@/i18n';
import { docOf } from '@/state/docs';
import { equal } from '@/state/equal';
import { newAsking, passGates } from '@/state/gates';
import { showSection } from '@/state/sections';
import { noteSend, outgoingOf } from '@/state/send';
import { allTabs, keepTab } from '@/state/tabs';
import { toast, toastError } from '@/ui/toast';
import { isOpen, type Live, liveOf, put, withView } from './store';

/** The parts that only take effect at the handshake. */
const AT_HANDSHAKE = [
  'url',
  'params',
  'pathParams',
  'headers',
  'auth',
  'settings',
  'connection',
] as const;

/** What the handshake used was edited since connecting. */
export const isStale = (doc: WebSocketDoc, { view }: Live): boolean =>
  !AT_HANDSHAKE.every((part) => equal(doc[part], view.doc[part]));

const socketOf = (id: string) => {
  const doc = docOf(id)?.doc;
  return doc?.kind === 'websocket' ? doc : null;
};

const blank = (session: string, doc: WebSocketDoc, step: number): SocketView => ({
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
  step,
});

/** Asks what must be asked. `null` when the user changes their mind or moved to another workspace. */
async function ready(
  id: string,
  message: SocketMessage,
  isMessage = false,
): Promise<(Outgoing & { isConfirmed: boolean }) | null> {
  const outgoing = outgoingOf(id);
  if (outgoing?.doc.kind !== 'websocket') return null;
  const isHere = whileHere();
  // A message on an open connection does not ask again what this connection already asked.
  const live = isMessage ? liveOf(id) : undefined;
  const asking = {
    ...newAsking(),
    answers: { ...live?.answers },
    isConfirmed: live?.isConfirmed ?? false,
  };
  const send = { ...outgoing, doc: { ...outgoing.doc, message } };
  const passed = await passGates({ send, isMessage }, asking);
  return passed && isHere() ? { ...send, ...passed, isConfirmed: asking.isConfirmed } : null;
}

/** The running connection attempt of each tab, including while still asking the user. */
const dialing = new Map<string, Promise<void>>();

/** The user is being asked before connecting, so pressing again opens no other dialog. */
const asking = new Set<string>();

/** Connects, or reconnects with what is being edited. */
export function connect(id: string): Promise<void> {
  const current = dialing.get(id);
  if (current && asking.has(id)) return current;
  const mine: Promise<void> = dial(id, () => dialing.get(id) === mine).finally(() => {
    if (dialing.get(id) === mine) dialing.delete(id);
  });
  dialing.set(id, mine);
  return mine;
}

/** Like `connect`, but if already connecting with exactly this, waits for that attempt. */
export function connectOnce(id: string): Promise<void> {
  const current = dialing.get(id);
  const live = liveOf(id);
  const doc = socketOf(id);
  const isSame = live?.view.state === 'connecting' && doc !== null && !isStale(doc, live);
  return current && (asking.has(id) || isSame) ? current : connect(id);
}

async function dial(id: string, isLatest: () => boolean): Promise<void> {
  asking.add(id);
  const passed = await ready(id, { type: 'text', text: '' }).finally(() => asking.delete(id));
  const doc = socketOf(id);
  if (!passed || !doc) return;
  const { doc: _, isConfirmed: __, ...place } = passed;
  const before = liveOf(id);
  const session = before?.session ?? crypto.randomUUID();
  const workspace = currentWorkspace();
  noteSend(session, id);
  const tab = allTabs().find((tab) => tab.type === 'item' && tab.id === id);
  if (tab?.preview) keepTab(tab);
  put(id, {
    session,
    view: blank(session, doc, before?.view.step ?? 0),
    ...(passed.answers && { answers: passed.answers }),
  });
  try {
    const view = await call('socket.connect', { session, doc, place });
    const live = liveOf(id);
    // The tab was closed, or it reconnected with a later edit.
    if (live?.session !== session || !isLatest()) return;
    put(id, withView(live, view), workspace);
    // When refused, the server's answer is what to read.
    const refused = view.state === 'closed' && view.report?.state !== 'cancelled';
    showSection('socket', id, refused ? 'handshake' : 'messages');
  } catch (error) {
    if (liveOf(id)?.session === session && isLatest()) put(id, before ?? null, workspace);
    toastError(t("Couldn't connect"), error);
  }
}

/** A later message waits for the earlier one, so they go out in the order pressed. */
const queues = new Map<string, Promise<void>>();

/**
 * The message is waiting for the connection. Pressing again out of impatience does not mean sending twice.
 */
const early = new Set<string>();

/** Sends a message on the open session, connecting first if not open. */
export async function send(id: string, message: SocketMessage): Promise<void> {
  const key = isOpen(liveOf(id)) ? null : JSON.stringify([id, message]);
  if (key) {
    if (early.has(key)) return;
    early.add(key);
  }
  const before = queues.get(id) ?? Promise.resolve();
  const mine = before
    .then(() => deliver(id, message))
    .catch((error) => toastError(t("Couldn't send the message"), error));
  queues.set(id, mine);
  await mine;
  if (key) early.delete(key);
  if (queues.get(id) === mine) queues.delete(id);
}

async function deliver(id: string, message: SocketMessage): Promise<void> {
  if (!isOpen(liveOf(id))) await connectOnce(id);
  if (!isOpen(liveOf(id))) return;
  const passed = await ready(id, message, true);
  const live = liveOf(id);
  if (!passed || !live) return;
  const { doc: _, isConfirmed, ...place } = passed;
  if (isConfirmed) put(id, { ...live, isConfirmed });
  const workspace = currentWorkspace();
  const sent = await call('socket.send', { session: live.session, message, place });
  const now = liveOf(id);
  if (now?.session !== live.session) return;
  const { held: __, ...rest } = now;
  put(id, sent.barred ? { ...rest, held: { barred: sent.barred, message } } : rest, workspace);
  if (sent.seq === null) return;
  showSection('socket', id, 'messages');
  if (!sent.missing.length) return;
  const names = sent.missing.map((name) => `{{${name}}}`).join(', ');
  toast(t('Sent, but some variables have no value: {names}', { names }), { kind: 'error' });
}

export function sendComposed(id: string): Promise<void> {
  const doc = socketOf(id);
  return doc ? send(id, doc.message) : Promise.resolve();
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

/** Stops connecting when connecting or waiting to reconnect. */
export async function disconnect(id: string, code?: number, reason?: string): Promise<void> {
  const mark = (isClosing: boolean) => {
    const live = liveOf(id);
    if (live && isOpen(live)) put(id, { ...live, isClosing });
  };
  mark(true);
  try {
    const session = liveOf(id)?.session;
    if (!session) return;
    await call('socket.disconnect', {
      session,
      ...(code === undefined ? {} : { code }),
      ...(reason ? { reason } : {}),
    });
  } catch (error) {
    mark(false);
    toastError(t("Couldn't disconnect"), error);
  }
}

export const retry = (id: string) =>
  ask(
    id,
    (session) => call('socket.retry', { session }),
    () => t("Couldn't reconnect"),
  );

export const ping = (id: string) =>
  ask(
    id,
    (session) => call('socket.ping', { session }),
    () => t("Couldn't send the ping"),
  );

/** Closing the tab disconnects and drops the kept messages. */
export function release(id: string): void {
  void ask(
    id,
    (session) => call('socket.disconnect', { session, forget: true }),
    () => t("Couldn't disconnect"),
  );
  put(id, null);
}
