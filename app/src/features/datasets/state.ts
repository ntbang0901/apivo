import { create } from 'zustand';
import type { DatasetShape, DatasetTrouble, DatasetWhat, SourceShape } from '@/engine/api';
import { recall, remember, useMemory } from '@/state/memory';

/** The part shown in a dataset's tab. `draft` is SQL not yet a view. */
export type Picked =
  { kind: 'source'; id: string } | { kind: 'view'; id: string } | { kind: 'draft' };

/** The rows that could be read. */
interface Rows {
  result: string;
  columns: { name: string; kind: string }[];
  rows: number;
}

export interface Run {
  job: string;
  what: DatasetWhat;
  params: string[];
  /** The source configuration at run time, to know when to run again. */
  read?: string | undefined;
  running: boolean;
  /** The readable result, missing while the query has no rows. */
  result?: string | undefined;
  columns: { name: string; kind: string }[];
  rows: number;
  /** The previous run's result, on screen until this run has its first row. */
  before?: Rows | undefined;
  elapsed?: number | undefined;
  trouble?: DatasetTrouble | undefined;
  /** The source is loading. */
  loading?: { source: string; done: number; total: number } | undefined;
  /** The screen holds only part of the result. */
  truncated?: boolean | undefined;
}

interface State {
  /** The state of each source of every viewed dataset. */
  shapes: Record<string, Record<string, SourceShape>>;
  /** Theo `runKey`. */
  runs: Record<string, Run>;
  /** The dataset expanded in the sidebar. */
  unfolded: Record<string, boolean>;
  /** Why a dataset has an unreadable source, including unopened datasets. */
  lost: Record<string, string>;
}

export const useDatasets = create<State>(() => ({
  shapes: {},
  runs: {},
  unfolded: {},
  lost: {},
}));

export const runKey = (dataset: string, part: Picked): string =>
  `${dataset}/${part.kind === 'draft' ? 'draft' : part.id}`;

const pickedKey = (dataset: string) => `dataset part ${dataset}`;
const draftKey = (dataset: string) => `dataset sql ${dataset}`;

export const usePicked = (dataset: string): Picked | null =>
  useMemory<Picked | null>(pickedKey(dataset), null)[0];

export const pickedOf = (dataset: string): Picked | null =>
  recall<Picked | null>(pickedKey(dataset), null);

export const pick = (dataset: string, part: Picked): void => remember(pickedKey(dataset), part);

/** A query not yet a view is also text the user typed, so it survives reloading the app. */
export const useDraft = (dataset: string): string => useMemory(draftKey(dataset), '')[0];

export const draftOf = (dataset: string): string => recall(draftKey(dataset), '');

export const writeDraft = (dataset: string, sql: string): void =>
  remember(draftKey(dataset), sql || null);

/** The result on screen, from this run or the previous one. */
export const rowsOf = ({ result, columns, rows, before }: Run): Rows | undefined =>
  result ? { result, columns, rows } : before;

/** A query that just became a view takes the result shown with it. */
export function adoptRun(from: string, to: string, sql: string): void {
  const { runs } = useDatasets.getState();
  const run = runs[from];
  // While a query is running later chunks still arrive at the old slot.
  if (!run || run.running || !('sql' in run.what) || run.what.sql !== sql) return;
  const { [from]: _, ...others } = runs;
  useDatasets.setState({ runs: { ...others, [to]: run } });
}

export function markTruncated(key: string, result: string): void {
  const run = useDatasets.getState().runs[key];
  if (run?.result !== result || run.truncated) return;
  useDatasets.setState(({ runs }) => ({ runs: { ...runs, [key]: { ...run, truncated: true } } }));
}

export function fillShape(dataset: string, { sources }: DatasetShape): void {
  const byId = Object.fromEntries(sources.map((source) => [source.id, source]));
  useDatasets.setState(({ shapes }) => ({ shapes: { ...shapes, [dataset]: byId } }));
}

export function fillSource(dataset: string, source: SourceShape): void {
  useDatasets.setState(({ shapes }) => ({
    shapes: { ...shapes, [dataset]: { ...shapes[dataset], [source.id]: source } },
  }));
}
