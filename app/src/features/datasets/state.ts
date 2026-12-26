import { create } from 'zustand';
import type { DatasetShape, DatasetTrouble, DatasetWhat, SourceShape } from '@/engine/api';

/** Phần đang xem trong tab của một dataset. `draft` là câu SQL chưa thành view. */
export type Picked =
  { kind: 'source'; id: string } | { kind: 'view'; id: string } | { kind: 'draft' };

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
  elapsed?: number | undefined;
  trouble?: DatasetTrouble | undefined;
  /** Nguồn đang được nạp. */
  loading?: { source: string; done: number; total: number } | undefined;
  /** Màn hình chỉ giữ một phần kết quả. */
  truncated?: boolean | undefined;
}

interface State {
  picked: Record<string, Picked>;
  drafts: Record<string, string>;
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
  picked: {},
  drafts: {},
  shapes: {},
  runs: {},
  unfolded: {},
  lost: {},
}));

export const runKey = (dataset: string, part: Picked): string =>
  `${dataset}/${part.kind === 'draft' ? 'draft' : part.id}`;

export const pick = (dataset: string, part: Picked): void =>
  useDatasets.setState(({ picked }) => ({ picked: { ...picked, [dataset]: part } }));

export const writeDraft = (dataset: string, sql: string): void =>
  useDatasets.setState(({ drafts }) => ({ drafts: { ...drafts, [dataset]: sql } }));

/** Câu vừa thành view thì kết quả đang xem đi theo nó. */
export function adoptRun(from: string, to: string, sql: string): void {
  const { runs } = useDatasets.getState();
  const run = runs[from];
  // Câu còn đang chạy thì các mẩu sau vẫn về chỗ cũ.
  if (!run || run.running || !('sql' in run.what) || run.what.sql !== sql) return;
  const { [from]: _, ...others } = runs;
  useDatasets.setState({ runs: { ...others, [to]: run } });
}

export function markTruncated(key: string): void {
  const run = useDatasets.getState().runs[key];
  if (!run || run.truncated) return;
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
