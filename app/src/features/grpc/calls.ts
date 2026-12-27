import { create } from 'zustand';
import type { GrpcCompose, GrpcMethodKind, Outgoing } from '@/engine/api';
import { call, currentWorkspace, whileHere } from '@/engine/client';
import { t } from '@/i18n';
import { keepApart } from '@/state/apart';
import { passGates } from '@/state/gates';
import { showSection } from '@/state/sections';
import { noteSend, onCarry, outgoingOf, showReport, useSends } from '@/state/send';
import { allTabs, keepTab, useTabs } from '@/state/tabs';
import { toastError } from '@/ui/toast';
import { readDefinition, useDefinitions } from './definitions';

export interface Running {
  send: string;
  /** Tên kho tin của lời gọi. */
  log: string;
  /** Luồng còn nhận thêm tin từ app. */
  canSend: boolean;
}

interface Calls {
  running: Record<string, Running>;
  /** Kho tin của một kết quả, theo ID của kết quả nên lưu nháp xong vẫn tìm ra. */
  logs: Record<string, string>;
  /** Tin đang chọn để soạn và gửi, theo tab. */
  chosen: Record<string, number>;
  /** Số lần các tin đã soạn của tab bị xóa hay đổi chỗ. */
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

/** Method đang chọn thuộc kiểu nào, `null` khi chưa biết định nghĩa. */
export function methodKind(id: string): GrpcMethodKind | null {
  const doc = outgoingOf(id)?.doc;
  if (doc?.kind !== 'grpc') return null;
  const services = useDefinitions.getState()[id]?.view?.services ?? [];
  const methods = services.flatMap((service) => service.methods);
  return methods.find((method) => method.path === doc.method)?.kind ?? null;
}

export const isStreaming = (kind: GrpcMethodKind | null): boolean =>
  kind === 'clientStream' || kind === 'bidi';

const tabOf = (running: Record<string, Running>, send: string): string | undefined =>
  Object.entries(running).find(([, one]) => one.send === send)?.[0];

/** Đang hỏi người dùng trước khi gọi, nên bấm lần nữa không mở thêm hộp thoại. */
const asking = new Set<string>();

export async function startCall(id: string): Promise<void> {
  const outgoing = outgoingOf(id);
  if (outgoing?.doc.kind !== 'grpc' || asking.has(id)) return;
  const isHere = whileHere();
  asking.add(id);
  let request: GrpcCompose | null = null;
  try {
    const passed = await passGates(outgoing);
    // Chưa biết method thuộc kiểu nào thì không biết có gửi thêm tin được không.
    if (passed && methodKind(id) === null) await readDefinition(id, { ask: true });
    request = passed && isHere() ? composeGrpc(passed) : null;
  } catch (error) {
    toastError(t('Chưa gọi được'), error);
  } finally {
    asking.delete(id);
  }
  if (!request) return;
  await cancelCall(id);
  // Tab mở tạm bị thay thì luồng bị hủy theo, nên gọi là giữ tab lại.
  const tab = allTabs().find((one) => one.id === id && one.preview);
  if (tab) keepTab(tab);
  const send = crypto.randomUUID();
  const log = `grpc/${id}`;
  const workspace = currentWorkspace();
  const kind = methodKind(id);
  const canSend = isStreaming(kind);
  // Luồng thì xem ở danh sách tin, kể cả sau khi đóng. Không chọn sẵn thì lúc đóng khung nhảy
  // về mục xem lần trước.
  if (kind && kind !== 'unary') showSection('grpc-response', id, 'grpc-stream');
  noteSend(send, id);
  useSends.setState(({ sending, reports: { [id]: old, ...reports } }) => ({
    sending: { ...sending, [id]: { send, startedAt: Date.now() } },
    // Luồng hiện tin đang tới, nên kết quả của lần trước phải nhường chỗ.
    reports: canSend || !old ? reports : { ...reports, [id]: old },
  }));
  useCalls.setState(({ running }) => ({ running: { ...running, [id]: { send, log, canSend } } }));
  try {
    const report = await call('grpc.call', { send, log, request });
    change(workspace, (calls) => {
      const tab = tabOf(calls.running, send);
      if (tab === undefined) return calls;
      showReport(tab, report);
      return { ...calls, logs: { ...calls.logs, [report.id]: log } };
    });
  } catch (error) {
    toastError(t('Chưa gọi được'), error);
  } finally {
    change(workspace, (calls) => {
      const tab = tabOf(calls.running, send);
      if (tab === undefined) return calls;
      const { [tab]: _, ...running } = calls.running;
      useSends.setState(({ sending: { [tab]: __, ...sending } }) => ({ sending }));
      return { ...calls, running };
    });
  }
}

export async function cancelCall(id: string): Promise<void> {
  const current = useCalls.getState().running[id];
  if (!current) return;
  try {
    await call('request.cancel', { send: current.send });
  } catch (error) {
    toastError(t('Chưa hủy được'), error);
  }
}

export async function say(id: string, texts: string[]): Promise<void> {
  const current = useCalls.getState().running[id];
  if (!current?.canSend) return;
  try {
    for (const text of texts) await call('grpc.say', { send: current.send, text });
  } catch (error) {
    toastError(t('Chưa gửi được tin'), error);
  }
}

/** Bấm nút gửi không được lấy con trỏ khỏi khung soạn, để gõ tiếp tin sau. */
export const keepCaret = (event: { preventDefault: () => void }) => event.preventDefault();

export function chooseMessage(id: string, index: number): void {
  useCalls.setState(({ chosen }) => ({ chosen: { ...chosen, [id]: index } }));
}

/**
 * Gọi khi tin bị xóa hay đổi chỗ. Ô soạn đi theo vị trí, nên giữ lịch sử của nó thì Mod+Z chép
 * chữ của tin vừa rời chỗ đè lên tin đang nằm đó.
 */
export function rearranged(id: string): void {
  useCalls.setState(({ arranged }) => ({
    arranged: { ...arranged, [id]: (arranged[id] ?? 0) + 1 },
  }));
}

/** Những tin đã soạn, theo thứ tự. */
export function composedMessages(id: string): string[] {
  const doc = outgoingOf(id)?.doc;
  return doc?.kind === 'grpc' ? doc.messages.map((message) => message.text) : [];
}

export function sayChosen(id: string): Promise<void> {
  const messages = composedMessages(id);
  const index = Math.min(useCalls.getState().chosen[id] ?? 0, messages.length - 1);
  return say(id, [messages[index] ?? '{}']);
}

export async function finishSending(id: string): Promise<void> {
  const current = useCalls.getState().running[id];
  if (!current?.canSend) return;
  const running = { ...useCalls.getState().running, [id]: { ...current, canSend: false } };
  useCalls.setState({ running });
  try {
    await call('grpc.finish', { send: current.send });
  } catch (error) {
    toastError(t('Chưa kết thúc gửi được'), error);
  }
}

onCarry((from, to) => {
  const { running, chosen } = useCalls.getState();
  const moved = running[from];
  const index = chosen[from];
  if (index !== undefined) chooseMessage(to, index);
  if (!moved) return;
  const { [from]: _, ...rest } = running;
  useCalls.setState({ running: { ...rest, [to]: moved } });
  useSends.setState(({ sending: { [from]: going, ...sending } }) => ({
    sending: going ? { ...sending, [to]: going } : sending,
  }));
});

// Đóng tab thì không còn chỗ nào dừng được luồng, nên dừng luôn.
useTabs.subscribe(() => {
  const ids = Object.keys(useCalls.getState().running);
  if (!ids.length) return;
  const open = new Set(allTabs().map((tab) => tab.id));
  for (const id of ids) if (!open.has(id)) void cancelCall(id);
});
