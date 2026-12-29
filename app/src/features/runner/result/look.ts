import { create } from 'zustand';
import type { RunComparison, RunRow } from '@/engine/api';
import { keepApart } from '@/state/apart';
import { aimAt, resultList } from '../aim';
import { type Loaded, useRuns } from '../runs';
import { type Filter, lapsOf, nextBad } from './rows';

/** What the user is viewing in a run's results. */
export interface Look {
  filter: Filter;
  query: string;
  /** The `seq` of the row in detail. */
  selected: number | null;
  /** The row the keyboard cursor is on, possibly an iteration name. */
  cursor: string | null;
  /** Iterations the user opened or folded. */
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

/** Opens a row's details, and its iteration if folded. */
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

/** Goes to the next or previous failed row. `false` when there is none. */
export function goToBad(run: number, step: 1 | -1): boolean {
  const loaded = useRuns.getState().opened[run];
  if (!loaded) return false;
  const look = lookOf(run);
  const find = (some: Look) =>
    nextBad(lapsOf(loaded.rows, loaded.items, some), look.selected, step);
  // A filter hiding every failed row is cleared, since the user asked to see them.
  const row = find(look) ?? find(NOTHING);
  if (!row) return false;
  if (!find(look)) changeLook(run, { filter: 'all', query: '' });
  select(run, row);
  // So R and Enter work at once on the row just reached.
  aimAt(resultList(run));
  return true;
}

/** The rows that did not pass, to rerun only them. */
export const badRows = ({ rows }: Loaded): RunRow[] =>
  rows.filter((row) => row && (row.outcome === 'failed' || row.outcome === 'error'));
