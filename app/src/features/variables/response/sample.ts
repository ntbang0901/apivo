import type { HistoryEntry, SendReport } from '@/engine/api';
import { call } from '@/engine/client';
import { useSends } from '@/state/send';

/** Số lớn hơn mức JavaScript giữ đúng được, giữ nguyên chữ số như server gửi. */
export class LongNumber {
  constructor(readonly text: string) {}
}

export type Json = null | boolean | number | string | LongNumber | Json[] | { [key: string]: Json };

export interface Sample {
  report: SendReport;
  /** `undefined` khi body không phải JSON, hoặc quá lớn để hiện. */
  json: Json | undefined;
  isTooLarge: boolean;
}

const MOST = 4 * 1024 * 1024;

/** Response mới nhất của một request: từ lần gửi trong phiên này, rồi tới lịch sử. */
export async function sampleOf(id: string): Promise<Sample | null> {
  const report = useSends.getState().reports[id] ?? (await fromHistory(id));
  if (!report?.response) return null;
  const isTooLarge = report.response.size > MOST;
  const text = isTooLarge ? null : (await call('response.text', { id: report.id })).text;
  return { report, json: text ? parse(text) : undefined, isTooLarge };
}

async function fromHistory(id: string): Promise<SendReport | null> {
  const entries: HistoryEntry[] = await call('history.list', { item: id, limit: 20 });
  const last = entries.find(({ status }) => status !== null);
  if (!last) return null;
  const { report, bodySaved } = await call('history.open', { id: last.id });
  return bodySaved ? report : null;
}

export function parse(text: string): Json | undefined {
  try {
    return JSON.parse(text, (_, value: Json, context?: { source?: string }) =>
      typeof value === 'number' && !Number.isSafeInteger(value) && context?.source
        ? new LongNumber(context.source)
        : value,
    ) as Json;
  } catch {
    return undefined;
  }
}
