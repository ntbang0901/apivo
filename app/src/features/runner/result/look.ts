import { create } from 'zustand';
import type { RunComparison, RunRow } from '@/engine/api';
import { keepApart } from '@/state/apart';
import { aimAt, resultList } from '../aim';
import { type Loaded, useRuns } from '../runs';
import { type Filter, lapsOf, nextBad } from './rows';

/** Người dùng đang xem gì trong kết quả của một lần chạy. */
export interface Look {
  filter: Filter;
  query: string;
  /** `seq` của dòng đang xem chi tiết. */
  selected: number | null;
  /** Dòng con trỏ bàn phím đang đứng, có thể là tên của một vòng. */
  cursor: string | null;
  /** Những vòng người dùng đã tự mở hay gập. */
  laps: Record<number, boolean>;
  comparison: RunComparison | null;
}

const NOTHING: Look = {
  filter: 'all',
  query: '',
  selected: null,
  cursor: null,
  laps: {},
  comparison: null,
};

const useLooks = create<Record<number, Look>>(() => ({}));
keepApart(useLooks.getState, (looks) => useLooks.setState(looks, true));

export const useLook = (run: number): Look => useLooks((looks) => looks[run] ?? NOTHING);
export const lookOf = (run: number): Look => useLooks.getState()[run] ?? NOTHING;

export const changeLook = (run: number, change: Partial<Look>): void =>
  useLooks.setState((looks) => ({ [run]: { ...(looks[run] ?? NOTHING), ...change } }));

export const keyOfRow = ({ seq }: Pick<RunRow, 'seq'>): string => `row ${seq}`;

/** Mở chi tiết của một dòng, và mở vòng chứa nó nếu vòng đó đang gập. */
export function select(run: number, row: Pick<RunRow, 'seq' | 'iteration'>): void {
  const { laps } = lookOf(run);
  changeLook(run, {
    selected: row.seq,
    cursor: keyOfRow(row),
    laps: { ...laps, [row.iteration]: true },
  });
}

export const selectedRow = (run: number): RunRow | null =>
  useRuns.getState().opened[run]?.rows[lookOf(run).selected ?? -1] ?? null;

/** Tới dòng hỏng kế tiếp hoặc ngay trước. `false` khi không có dòng hỏng nào. */
export function goToBad(run: number, step: 1 | -1): boolean {
  const loaded = useRuns.getState().opened[run];
  if (!loaded) return false;
  const look = lookOf(run);
  const find = (some: Look) =>
    nextBad(lapsOf(loaded.rows, loaded.items, some), look.selected, step);
  // Bộ lọc đang giấu hết các dòng hỏng thì bỏ lọc, vì người dùng vừa đòi xem chúng.
  const row = find(look) ?? find(NOTHING);
  if (!row) return false;
  if (!find(look)) changeLook(run, { filter: 'all', query: '' });
  select(run, row);
  // Để R và Enter làm việc ngay với dòng vừa tới.
  aimAt(resultList(run));
  return true;
}

/** Những dòng không đạt, để chạy lại riêng chúng. */
export const badRows = ({ rows }: Loaded): RunRow[] =>
  rows.filter((row) => row && (row.outcome === 'failed' || row.outcome === 'error'));
