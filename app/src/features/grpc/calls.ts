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

/** `null` khi chưa biết định nghĩa. */
function kindOf(id: string, path: string): GrpcMethodKind | null {
  const methods = methodsOf(useDefinitions.getState()[id]?.view);
  return methods.find((method) => method.path === path)?.kind ?? null;
}

export const isStreaming = (kind: GrpcMethodKind | null): boolean =>
  kind === 'clientStream' || kind === 'bidi';

const tabOf = (running: Record<string, Running>, send: string): string | undefined =>
  Object.entries(running).find(([, one]) => one.send === send)?.[0];

/**
 * Hai cửa sổ mở cùng một request thì mỗi cửa sổ có kho tin riêng, không xóa của nhau. Tải lại trang
 * dùng lại tên cũ, nếu không kho của lần trước nằm lại trong bộ nhớ.
 */
function logOf(id: string): string {
  const owner = readOwn(LOGS) ?? WINDOW;
  writeOwn(LOGS, owner);
  return `grpc/${owner}/${id}`;
}
const LOGS = 'grpcLogs';

/**
 * Những lời gọi mà phần ruột chưa trả lời. Lúc tải lại trang, trình duyệt làm hỏng lời gọi trước khi
 * báo là trang sắp mất, nên `running` khi đó đã trống dù luồng vẫn mở.
 */
const unanswered = new Set<string>();

/** Đang hỏi người dùng trước khi gọi, nên bấm lần nữa không mở thêm hộp thoại. */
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
  // Tab mở tạm bị thay thì luồng bị hủy theo, nên gọi là giữ tab lại.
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
    // Luồng hiện tin đang tới, nên kết quả của lần trước phải nhường chỗ.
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

/** Không chọn sẵn thì lúc luồng đóng khung nhảy về mục xem lần trước. */
function showStream(id: string, kind: GrpcMethodKind): void {
  if (kind !== 'unary') showSection('grpc-response', id, 'grpc-stream');
}

/**
 * Chưa có định nghĩa thì phần ruột hỏi server ngay trong lời gọi, nên luồng mở rồi mới biết có gửi
 * thêm tin được không. Trả về hàm ngừng đợi.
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

/** Không cửa sổ nào khác biết tới những luồng này, nên rời đi mà không hủy là chúng mở mãi. */
async function hangUp(): Promise<void> {
  const sends = [...unanswered];
  unanswered.clear();
  await Promise.all(sends.map((send) => call('request.cancel', { send })));
}
beforeLeaving(hangUp);
beforeClosing(hangUp);

// Đóng tab thì không còn chỗ nào dừng được luồng, nên dừng luôn.
useTabs.subscribe(() => {
  const ids = Object.keys(useCalls.getState().running);
  if (!ids.length) return;
  const open = new Set(allTabs().map((tab) => tab.id));
  for (const id of ids) if (!open.has(id)) void cancelCall(id);
});
