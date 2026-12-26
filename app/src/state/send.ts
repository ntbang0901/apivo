import { create } from 'zustand';
import type { Compose, SendReport } from '@/engine/api';
import { call, currentWorkspace } from '@/engine/client';
import { keepApart } from './apart';
import { docOf } from './docs';
import type { TabData } from './tabs';
import { activeEnvironment } from './variables';

interface Sending {
  /** Tên của lần gửi, để hủy đúng lần này. */
  send: string;
  startedAt: number;
}

interface Sends {
  sending: Record<string, Sending>;
  reports: Record<string, SendReport>;
}

/** Lần gửi đang chạy và kết quả gần nhất của từng request đang mở. */
export const useSends = create<Sends>(() => ({ sending: {}, reports: {} }));

/** Người dùng có thể đã sang workspace khác trong lúc đợi trả lời. */
const change = keepApart(useSends.getState, (sends) => useSends.setState(sends));

/** Lần gửi nào là của tab nào. Request chưa lưu không có cách khác để tìm lại từ console. */
const tabs = new Map<string, string>();
export const tabOfSend = (send: string): string | undefined => tabs.get(send);

/** Request đang soạn ở dạng phần ruột cần, kể cả khi chưa lưu. */
export function composeOf(id: string): Compose | null {
  const open = docOf(id);
  if (open?.doc.kind !== 'request') return null;
  const { kind: _, ...doc } = open.doc;
  const environment = activeEnvironment();
  return {
    doc,
    ...(open.saved ? { item: id } : { draft: id }),
    ...(open.parent ? { parent: open.parent } : {}),
    ...(environment ? { environment } : {}),
  };
}

export async function sendRequest(id: string): Promise<SendReport | null> {
  const request = composeOf(id);
  if (!request) return null;
  // Bấm gửi lần nữa là bỏ lần đang chạy.
  await cancelSend(id);
  const send = crypto.randomUUID();
  tabs.set(send, id);
  const workspace = currentWorkspace();
  useSends.setState(({ sending }) => ({
    sending: { ...sending, [id]: { send, startedAt: Date.now() } },
  }));
  try {
    const report = await call('request.send', { send, request });
    change(workspace, (sends) =>
      sends.sending[id]?.send === send
        ? { ...sends, reports: { ...sends.reports, [id]: report } }
        : sends,
    );
    return report;
  } finally {
    change(workspace, (sends) => {
      if (sends.sending[id]?.send !== send) return sends;
      const { [id]: _, ...sending } = sends.sending;
      return { ...sends, sending };
    });
  }
}

export async function cancelSend(id: string): Promise<void> {
  const current = useSends.getState().sending[id];
  if (current) await call('request.cancel', { send: current.send });
}

export function showReport(id: string, report: SendReport): void {
  useSends.setState(({ reports }) => ({ reports: { ...reports, [id]: report } }));
}

/** Tên của kết quả đang hiện trong một tab. Với tab của request thì đó là ID của nó. */
export const reportKey = ({ type, id }: TabData): string =>
  type === 'item' ? id : `${type} ${id}`;

/** Kết quả hiện ngoài khung soạn thì phải nhớ nó là của request nào. */
const requests = new Map<string, string>();

/** Request đã cho ra kết quả hiện dưới tên này. */
export const requestOf = (key: string): string => requests.get(key) ?? key;

/** Hiện một kết quả ở nơi khác, ví dụ trong một lần chạy collection. */
export function showReportOf(key: string, request: string | null, report: SendReport): void {
  requests.set(key, request ?? '');
  showReport(key, report);
}

/** Chạy lại script sau khi nhận với response đang hiện. Request không được gửi lại. */
export async function retestRequest(id: string): Promise<SendReport | null> {
  const request = composeOf(id);
  const before = useSends.getState().reports[id];
  if (!request || !before) return null;
  const workspace = currentWorkspace();
  const report = await call('request.retest', { request, report: before });
  // Trong lúc đợi, người dùng có thể đã gửi lại hoặc xem một lần gửi khác.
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
