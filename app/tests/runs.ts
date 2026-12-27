import type { OpenedRun, RunCounts, RunEntry, RunItemInfo, RunRow } from '@/engine/api';
import { blankConfig } from '@/features/runner/config';

/** Các mẩu của một lần chạy collection, cho test giao diện. */
export const runRow = (seq: number, change: Partial<RunRow> = {}): RunRow => ({
  seq,
  iteration: 0,
  item: 0,
  outcome: 'passed',
  status: 200,
  elapsed: 12,
  size: 34,
  passed: 1,
  tests: 1,
  attempt: 1,
  warnings: 0,
  problem: null,
  ...change,
});

export const itemInfo = (name: string, path: string[] = ['Kho']): RunItemInfo => ({
  id: name,
  name,
  method: 'GET',
  path,
});

export const runCounts = (change: Partial<RunCounts> = {}): RunCounts => ({
  planned: 1,
  done: 1,
  passed: 1,
  failed: 0,
  errors: 0,
  skipped: 0,
  warned: 0,
  tests: 1,
  testsFailed: 0,
  ...change,
});

export const runEntry = (id: number, change: Partial<RunEntry> = {}): RunEntry => ({
  id,
  at: 1_700_000_000_000 + id * 60_000,
  name: 'Kho',
  targets: ['kho'],
  environment: null,
  environmentName: '',
  source: 'app',
  state: 'completed',
  elapsed: 1200,
  counts: runCounts(),
  monitor: null,
  trigger: null,
  ...change,
});

export const openedRun = (id: number, change: Partial<OpenedRun> = {}): OpenedRun => ({
  entry: runEntry(id),
  setup: { config: blankConfig(), only: [], iterations: 1 },
  items: [itemInfo('Xem kho')],
  summary: null,
  ...change,
});
