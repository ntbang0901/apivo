import { create } from 'zustand';
import type { DatasetShape, DatasetTrouble, DatasetWhat, SourceShape } from '@/engine/api';
import { recall, remember, useMemory } from '@/state/memory';

/** Phần đang xem trong tab của một dataset. `draft` là câu SQL chưa thành view. */
export type Picked =
  { kind: 'source'; id: string } | { kind: 'view'; id: string } | { kind: 'draft' };

/** Những dòng đang đọc được. */
interface Rows {
  result: string;
  columns: { name: string; kind: string }[];
  rows: number;
}

export interface Run {
  job: string;
  what: DatasetWhat;
  params: string[];
  /** Cấu hình của nguồn lúc chạy, để biết khi nào phải chạy lại. */
  read?: string | undefined;
  running: boolean;
  /** Kết quả đang đọc được, thiếu khi câu chưa có dòng nào. */
  result?: string | undefined;
  columns: { name: string; kind: string }[];
  rows: number;
  /** Kết quả của lần chạy trước, còn trên màn hình cho tới khi lần này có dòng đầu tiên. */
  before?: Rows | undefined;
  elapsed?: number | undefined;
  trouble?: DatasetTrouble | undefined;
  /** Nguồn đang được nạp. */
  loading?: { source: string; done: number; total: number } | undefined;
  /** Màn hình chỉ giữ một phần kết quả. */
  truncated?: boolean | undefined;
}

interface State {
  /** Tình trạng từng nguồn của mỗi dataset đã xem. */
  shapes: Record<string, Record<string, SourceShape>>;
  /** Theo `runKey`. */
  runs: Record<string, Run>;
  /** Dataset đang xổ ra trong thanh bên. */
  unfolded: Record<string, boolean>;
  /** Vì sao một dataset có nguồn không đọc được, kể cả dataset chưa mở. */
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

/** Câu chưa thành view cũng là chữ người dùng gõ, nên tải lại app vẫn còn. */
export const useDraft = (dataset: string): string => useMemory(draftKey(dataset), '')[0];

export const draftOf = (dataset: string): string => recall(draftKey(dataset), '');

export const writeDraft = (dataset: string, sql: string): void =>
  remember(draftKey(dataset), sql || null);

/** Kết quả đang nằm trên màn hình, của lần này hoặc của lần trước. */
export const rowsOf = ({ result, columns, rows, before }: Run): Rows | undefined =>
  result ? { result, columns, rows } : before;

/** Câu vừa thành view thì kết quả đang xem đi theo nó. */
export function adoptRun(from: string, to: string, sql: string): void {
  const { runs } = useDatasets.getState();
  const run = runs[from];
  // Câu còn đang chạy thì các mẩu sau vẫn về chỗ cũ.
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
