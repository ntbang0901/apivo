import type { HistoryEntry, RequestDoc, SendReport, SentRequest } from '@/engine/api';
import { blankRequest } from '@/state/blank';

/** Một dòng lịch sử, một kết quả và một request đã gửi, cho test giao diện. */
export const entryOf = (id: number, change: Partial<HistoryEntry> = {}): HistoryEntry => ({
  id,
  at: 1_700_000_000_000 + id * 1000,
  item: null,
  name: '',
  method: 'GET',
  url: `https://a.test/${id}`,
  status: 200,
  elapsed: 12,
  size: 34,
  error: null,
  source: 'send',
  kept: false,
  ...change,
});

export const reportOf = (id: string, history: number | null): SendReport => ({
  id,
  history,
  at: 1_700_000_000_000,
  state: 'answered',
  error: null,
  response: null,
  grpc: null,
  hops: [],
  tests: [],
  scriptErrors: [],
  warnings: [],
  missingVariables: [],
  visualizer: null,
  barred: [],
  lockedScript: false,
  stale: [],
  elapsed: 12,
});

export const sentOf = (entry: HistoryEntry, doc: Partial<RequestDoc> = {}): SentRequest => ({
  entry,
  doc: blankRequest({ url: entry.url, method: entry.method, ...doc }),
  parent: null,
  exact: true,
});
