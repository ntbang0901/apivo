import { create } from 'zustand';
import type { Compose, SendReport } from '@/engine/api';
import { call } from '@/engine/client';
import { docOf } from './docs';
import { activeEnvironment } from './variables';

interface Sending {
  /** Tên của lần gửi, để hủy đúng lần này. */
  send: string;
  startedAt: number;
}

/** Lần gửi đang chạy và kết quả gần nhất của từng request đang mở. */
export const useSends = create<{
  sending: Record<string, Sending>;
  reports: Record<string, SendReport>;
}>(() => ({ sending: {}, reports: {} }));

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
  useSends.setState(({ sending }) => ({
    sending: { ...sending, [id]: { send, startedAt: Date.now() } },
  }));
  try {
    const report = await call('request.send', { send, request });
    if (useSends.getState().sending[id]?.send === send) showReport(id, report);
    return report;
  } finally {
    useSends.setState(({ sending }) => {
      if (sending[id]?.send !== send) return {};
      const { [id]: _, ...rest } = sending;
      return { sending: rest };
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

export function clearReport(id: string): void {
  useSends.setState(({ reports: { [id]: _, ...reports } }) => ({ reports }));
}
