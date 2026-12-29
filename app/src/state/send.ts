import { create } from 'zustand';
import type { Compose, Outgoing, SendReport } from '@/engine/api';
import { call, currentWorkspace, whileHere } from '@/engine/client';
import { keepApart } from './apart';
import { docOf, useDocs } from './docs';
import { onEngine } from './events';
import { passGates } from './gates';
import type { TabData } from './tabs';
import { isItem } from './tree';
import { trials } from './trials';
import { activeEnvironment } from './variables';

interface Sending {
  /** The send's name, to cancel exactly this one. */
  send: string;
  startedAt: number;
  /** `host:port` being connected to, `null` once connected and awaiting an answer. Absent while preparing. */
  connecting?: string | null;
  /** Names of external secret stores being awaited for a value. */
  stores?: string[];
}

/** The arriving response of a send, headers already in. */
export interface Receiving {
  send: string;
  /** The response's name in memory. */
  id: string;
  /** Changes when the server is asked again, and what was read before is discarded. */
  turn: number;
  bytes: number;
  events: number;
  /** Fully received, only waiting for the post-response script. */
  done: boolean;
}

interface Sends {
  sending: Record<string, Sending>;
  receiving: Record<string, Receiving>;
  reports: Record<string, SendReport>;
}

/** The running send and latest result of each open request. */
export const useSends = create<Sends>(() => ({ sending: {}, receiving: {}, reports: {} }));

/** The user may have moved to another workspace while waiting for the answer. */
const change = keepApart(useSends.getState, (sends) => useSends.setState(sends));

/** Which send belongs to which tab. An unsaved request has no other way back from the console. */
const tabs = new Map<string, { id: string; workspace: string | null }>();
export const tabOfSend = (send: string): string | undefined => tabs.get(send)?.id;

type Carried = (from: string, to: string) => void;
const carried = new Set<Carried>();
/** A feature keeping something per tab listens here to move it when a draft is saved. */
export const onCarry = (move: Carried): void => {
  carried.add(move);
};
export const carry = (from: string, to: string): void => {
  for (const move of carried) move(from, to);
};

/** `map` with the entry of `from` moved to `to`. */
function rekeyed<T>(map: Record<string, T>, from: string, to: string): Record<string, T> {
  const { [from]: moved, ...rest } = map;
  return moved ? { ...rest, [to]: moved } : map;
}

// A draft saved while sending takes that send with it, so it can still be seen and stopped.
onCarry((from, to) => {
  for (const tab of tabs.values()) if (tab.id === from) tab.id = to;
  useSends.setState(({ sending, receiving }) => ({
    sending: rekeyed(sending, from, to),
    receiving: rekeyed(receiving, from, to),
  }));
});

/**
 * Work not going through `sendRequest` but still writing to the console, for example a connection or a gRPC
 * call.
 */
export const noteSend = (send: string, tab: string): void => {
  tabs.set(send, { id: tab, workspace: currentWorkspace() });
};

/** The request as sent for the latest result of each tab, since the user may have edited since. */
const sent = new Map<string, { report: string; request: Compose }>();

// A request can carry a body of tens of MB. When its tab is reopened, history already says what was sent.
useDocs.subscribe(({ docs }) => {
  for (const id of sent.keys()) if (!docs[id]) sent.delete(id);
});

/** `null` when the shown result was not just sent by this tab, for example reopened from history. */
export function sentRequest(id: string, report: SendReport): Compose | null {
  const last = sent.get(id);
  return last?.report === report.id ? last.request : null;
}

/** Where the item open in this tab takes variables, authorization and scripts. */
export function placeOf(id: string): Omit<Outgoing, 'doc'> {
  const open = docOf(id);
  const environment = activeEnvironment();
  const tried = trials();
  return {
    ...(Object.keys(tried).length ? { trials: tried } : {}),
    ...(open?.saved ? { item: id } : { draft: id }),
    ...(open?.parent ? { parent: open.parent } : {}),
    ...(environment ? { environment } : {}),
  };
}

/** The item being edited, any kind, even unsaved. */
export function outgoingOf(id: string): Outgoing | null {
  const doc = docOf(id)?.doc;
  return doc && isItem(doc.kind) ? { doc, ...placeOf(id) } : null;
}

/** `null` when it is not an HTTP request. */
export function composed({ doc, ...place }: Outgoing): Compose | null {
  if (doc.kind !== 'request') return null;
  const { kind: _, ...request } = doc;
  return { doc: request, ...place };
}

/** The request being edited in the shape the engine needs, even unsaved. */
export function composeOf(id: string): Compose | null {
  const outgoing = outgoingOf(id);
  return outgoing && composed(outgoing);
}

/** History is recorded under the ID at send time, so a draft saved since then has to move it. */
export async function adoptHistory(send: string, draft: string | null | undefined): Promise<void> {
  const to = tabOfSend(send);
  if (!draft || !to || to === draft) return;
  await call('history.adopt', { from: draft, to }).catch(() => {});
}

type Prepare = (id: string, report: SendReport) => Promise<unknown>;
const preparing = new Set<Prepare>();
/** Work that should finish before the result shows, so the pane changes once instead of blank then filled. */
export const onAnswer = (prepare: Prepare): void => {
  preparing.add(prepare);
};

/** Longer than this, show the result anyway, the rest arriving later. */
const PREPARE_MOST = 200;

async function prepare(id: string, report: SendReport): Promise<void> {
  if (!preparing.size) return;
  let timer: ReturnType<typeof setTimeout> | undefined;
  const enough = new Promise((done) => {
    timer = setTimeout(done, PREPARE_MOST);
  });
  const work = Promise.allSettled([...preparing].map((one) => one(id, report)));
  await Promise.race([work, enough]);
  clearTimeout(timer);
}

/** The user is being asked before sending, so pressing send again opens no other dialog. */
const asking = new Set<string>();

async function ready(id: string): Promise<Compose | null> {
  const outgoing = outgoingOf(id);
  if (outgoing?.doc.kind !== 'request' || asking.has(id)) return null;
  const isHere = whileHere();
  asking.add(id);
  try {
    const passed = await passGates({ send: outgoing });
    return passed && isHere() ? composed({ ...outgoing, ...passed }) : null;
  } finally {
    asking.delete(id);
  }
}

/** `null` when nothing was sent: the tab is not a request, or the user changed their mind when asked. */
export async function sendRequest(id: string): Promise<SendReport | null> {
  const request = await ready(id);
  if (!request) return null;
  // Pressing send again abandons the running one.
  await cancelSend(id);
  const send = crypto.randomUUID();
  const workspace = currentWorkspace();
  const isHere = whileHere();
  tabs.set(send, { id, workspace });
  /** The tab holding this send, which changes when a draft is saved midway. */
  const at = () => tabs.get(send)?.id ?? id;
  useSends.setState(({ sending }) => ({
    sending: { ...sending, [id]: { send, startedAt: Date.now() } },
  }));
  try {
    const report = await call('request.send', { send, request });
    if (docOf(at())) sent.set(at(), { report: report.id, request });
    await prepare(at(), report);
    change(workspace, (sends) =>
      sends.sending[at()]?.send === send
        ? { ...sends, reports: { ...sends.reports, [at()]: report } }
        : sends,
    );
    return report;
  } finally {
    flowing.delete(send);
    change(workspace, (sends) => {
      if (sends.sending[at()]?.send !== send) return sends;
      const { [at()]: _, ...sending } = sends.sending;
      const { [at()]: __, ...receiving } = sends.receiving;
      return { ...sends, sending, receiving };
    });
    if (isHere()) await adoptHistory(send, request.draft);
  }
}

export async function cancelSend(id: string): Promise<void> {
  const current = useSends.getState().sending[id];
  if (current) await call('request.cancel', { send: current.send });
}

/** The user pressed stop. While receiving, keep what arrived as a response, otherwise cancel the send. */
export async function stopSend(id: string): Promise<void> {
  const current = useSends.getState().receiving[id];
  if (current && !current.done) await call('request.stop', { send: current.send });
  else await cancelSend(id);
}

/** This window's sends whose body is arriving, in every workspace. */
const flowing = new Set<string>();

/** With the window going nobody can press stop, and the server may never close. */
export async function stopReceiving(): Promise<void> {
  await Promise.all([...flowing].map((send) => call('request.stop', { send }).catch(() => {})));
}

function advance(send: string, step: (current: Sending) => Partial<Sending>): void {
  const tab = tabs.get(send);
  if (!tab) return;
  change(tab.workspace, (sends) => {
    const current = sends.sending[tab.id];
    if (current?.send !== send) return sends;
    const next = { ...current, ...step(current) };
    return { ...sends, sending: { ...sends.sending, [tab.id]: next } };
  });
}

onEngine('sending', ({ send, connecting }) => advance(send, () => ({ connecting })));

/** The stores still being waited for, after one starts or finishes being read. */
export function storesAfter(stores: string[], store: string, done: boolean): string[] {
  const at = stores.indexOf(store);
  return done ? stores.filter((_, index) => index !== at) : [...stores, store];
}

onEngine('readingStore', ({ send, store, done }) =>
  advance(send, ({ stores = [] }) => ({ stores: storesAfter(stores, store, done) })),
);

onEngine('receiving', ({ send, id, turn, bytes, events, done }) => {
  const tab = tabs.get(send);
  if (!tab) return;
  if (done) flowing.delete(send);
  else flowing.add(send);
  change(tab.workspace, (sends) =>
    sends.sending[tab.id]?.send === send
      ? {
          ...sends,
          receiving: { ...sends.receiving, [tab.id]: { send, id, turn, bytes, events, done } },
        }
      : sends,
  );
});

export function showReport(id: string, report: SendReport): void {
  useSends.setState(({ reports }) => ({ reports: { ...reports, [id]: report } }));
}

/** The name of the result shown in a tab. For a request tab that is its ID. */
export const reportKey = ({ type, id }: TabData): string =>
  type === 'item' ? id : `${type} ${id}`;

/** A result shown outside the editor has to remember which request it belongs to. */
const requests = new Map<string, string>();

/** The request that produced the result shown under this name. */
export const requestOf = (key: string): string => requests.get(key) ?? key;

/** Shows a result elsewhere, for example inside a collection run. */
export function showReportOf(key: string, request: string | null, report: SendReport): void {
  requests.set(key, request ?? '');
  showReport(key, report);
}

/** Reruns the post-response script against the shown response. The request is not sent again. */
export async function retestRequest(id: string): Promise<SendReport | null> {
  const request = composeOf(id);
  const before = useSends.getState().reports[id];
  if (!request || !before) return null;
  const workspace = currentWorkspace();
  const report = await call('request.retest', { request, report: before });
  // Meanwhile the user may have sent again or viewed another send.
  change(workspace, (sends) =>
    sends.reports[id] === before
      ? { ...sends, reports: { ...sends.reports, [id]: report } }
      : sends,
  );
  return report;
}

export function clearReport(id: string): void {
  requests.delete(id);
  useSends.setState(({ reports: { [id]: _, ...reports } }) => ({ reports }));
}
