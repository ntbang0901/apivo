import { create } from 'zustand';
import type { GrpcCompose, GrpcMethodKind, Outgoing } from '@/engine/api';
import { call, currentWorkspace, whileHere } from '@/engine/client';
import { t } from '@/i18n';
import { keepApart } from '@/state/apart';
import { onEngine } from '@/state/events';
import { beforeLeaving } from '@/state/farewell';
import { passGates } from '@/state/gates';
import { beforeLeaving as beforeClosing } from '@/state/leaving';
import { readOwn, WINDOW, writeOwn } from '@/state/own';
import { showSection } from '@/state/sections';
import {
  adoptHistory,
  noteSend,
  onCarry,
  outgoingOf,
  showReport,
  tabOfSend,
  useSends,
} from '@/state/send';
import { allTabs, keepTab, useTabs } from '@/state/tabs';
import { toastError } from '@/ui/toast';
import { methodsOf, readDefinition, useDefinitions } from './definitions';

export interface Running {
  send: string;
  /** The name of the call's message store. */
  log: string;
  /** The stream still accepts messages from the app. */
  canSend: boolean;
}

interface Calls {
  running: Record<string, Running>;
  /** The message store of a result, keyed by result ID so it is still found after saving the draft. */
  logs: Record<string, string>;
  /** The message selected for editing and sending, per tab. */
  chosen: Record<string, number>;
  /** How many times a tab's composed messages were deleted or reordered. */
  arranged: Record<string, number>;
}

export const useCalls = create<Calls>(() => ({
  running: {},
  logs: {},
  chosen: {},
  arranged: {},
}));

const change = keepApart(useCalls.getState, (calls) => useCalls.setState(calls));

export const composeGrpc = ({ doc, ...place }: Outgoing): GrpcCompose | null => {
  if (doc.kind !== 'grpc') return null;
  const { kind: _, ...grpc } = doc;
  return { doc: grpc, ...place };
};

/** `null` while the definition is unknown. */
function kindOf(id: string, path: string): GrpcMethodKind | null {
  const methods = methodsOf(useDefinitions.getState()[id]?.view);
  return methods.find((method) => method.path === path)?.kind ?? null;
}

export const isStreaming = (kind: GrpcMethodKind | null): boolean =>
  kind === 'clientStream' || kind === 'bidi';

const tabOf = (running: Record<string, Running>, send: string): string | undefined =>
  Object.entries(running).find(([, one]) => one.send === send)?.[0];

/**
 * Two windows on the same request each have their own message store and do not clear the other's. Reloading
 * the page reuses the old name, or the previous store would stay in memory.
 */
function logOf(id: string): string {
  const owner = readOwn(LOGS) ?? WINDOW;
  writeOwn(LOGS, owner);
  return `grpc/${owner}/${id}`;
}
const LOGS = 'grpcLogs';

/**
 * Calls the engine has not answered. When reloading, the browser fails the call before announcing the page is
 * going, so `running` is already empty while the stream is open.
 */
const unanswered = new Set<string>();

/** The user is being asked before calling, so pressing again does not open another dialog. */
const asking = new Set<string>();

export async function startCall(id: string): Promise<void> {
  const outgoing = outgoingOf(id);
  if (outgoing?.doc.kind !== 'grpc' || asking.has(id)) return;
  const isHere = whileHere();
  asking.add(id);
  let request: GrpcCompose | null = null;
  try {
    const passed = await passGates({ send: outgoing });
    request = passed && isHere() ? composeGrpc({ ...outgoing, ...passed }) : null;
  } catch (error) {
    toastError(t('The call could not be made'), error);
  } finally {
    asking.delete(id);
  }
  if (!request) return;
  await cancelCall(id);
  // Replacing a temporary tab cancels its stream, so calling keeps the tab.
  const tab = allTabs().find((one) => one.id === id && one.preview);
  if (tab) keepTab(tab);
  const send = crypto.randomUUID();
  const log = logOf(id);
  const workspace = currentWorkspace();
  const { method } = request.doc;
  const kind = kindOf(id, method);
  noteSend(send, id);
  useSends.setState(({ sending, reports: { [id]: old, ...reports } }) => ({
    sending: { ...sending, [id]: { send, startedAt: Date.now() } },
    // The stream shows messages arriving, so the previous result has to make way.
    reports: isStreaming(kind) || !old ? reports : { ...reports, [id]: old },
  }));
  useCalls.setState(({ running }) => ({
    running: { ...running, [id]: { send, log, canSend: isStreaming(kind) } },
  }));
  const stop = kind ? showStream(id, kind) : learnKind(send, log, method);
  try {
    unanswered.add(send);
    const report = await call('grpc.call', { send, log, request });
    unanswered.delete(send);
    change(workspace, (calls) => {
      const tab = tabOf(calls.running, send);
      if (tab === undefined) return calls;
      showReport(tab, report);
      return { ...calls, logs: { ...calls.logs, [report.id]: log } };
    });
  } catch (error) {
    toastError(t('The call could not be made'), error);
  } finally {
    stop?.();
    change(workspace, (calls) => {
      const tab = tabOf(calls.running, send);
      if (tab === undefined) return calls;
      const { [tab]: _, ...running } = calls.running;
      useSends.setState(({ sending: { [tab]: __, ...sending } }) => ({ sending }));
      return { ...calls, running };
    });
    if (!kind && isHere()) void readDefinition(tabOfSend(send) ?? id);
    if (isHere()) await adoptHistory(send, request.draft);
  }
}

/** Without preselecting, the pane jumps to the last viewed section when the stream closes. */
function showStream(id: string, kind: GrpcMethodKind): void {
  if (kind !== 'unary') showSection('grpc-response', id, 'grpc-stream');
}

/**
 * Without a definition the engine asks the server within the call itself, so only once the stream opens is it
 * known whether more messages can be sent. Returns a function that stops waiting.
 */
function learnKind(send: string, log: string, method: string): () => void {
  let isDone = false;
  const learn = async () => {
    const before = tabOf(useCalls.getState().running, send);
    if (before) await readDefinition(before);
    const id = tabOf(useCalls.getState().running, send);
    const kind = id && kindOf(id, method);
    if (isDone || !kind) return;
    stop();
    showStream(id, kind);
    if (!isStreaming(kind)) return;
    useSends.setState(({ reports: { [id]: _, ...reports } }) => ({ reports }));
    useCalls.setState(({ running }) => ({
      running: { ...running, [id]: { send, log, canSend: true } },
    }));
  };
  const unlisten = onEngine('liveChanged', (event) => event.log === log && void learn());
  const stop = () => {
    isDone = true;
    unlisten();
  };
  return stop;
}

export async function cancelCall(id: string): Promise<void> {
  const current = useCalls.getState().running[id];
  if (!current) return;
  try {
    await call('request.cancel', { send: current.send });
  } catch (error) {
    toastError(t("Couldn't cancel"), error);
  }
}

onCarry((from, to) => {
  const { running, chosen } = useCalls.getState();
  const moved = running[from];
  const index = chosen[from];
  if (index !== undefined) useCalls.setState({ chosen: { ...chosen, [to]: index } });
  if (!moved) return;
  const { [from]: _, ...rest } = running;
  useCalls.setState({ running: { ...rest, [to]: moved } });
});

/** No other window knows these streams, so leaving without cancelling keeps them open forever. */
async function hangUp(): Promise<void> {
  const sends = [...unanswered];
  unanswered.clear();
  await Promise.all(sends.map((send) => call('request.cancel', { send })));
}
beforeLeaving(hangUp);
beforeClosing(hangUp);

// Closing the tab leaves nowhere to stop the stream, so it stops.
useTabs.subscribe(() => {
  const ids = Object.keys(useCalls.getState().running);
  if (!ids.length) return;
  const open = new Set(allTabs().map((tab) => tab.id));
  for (const id of ids) if (!open.has(id)) void cancelCall(id);
});
