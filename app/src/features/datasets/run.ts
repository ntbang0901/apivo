import type { DatasetDoc, DatasetTrouble, DatasetWhat } from '@/engine/api';
import { call, EngineError, errorMessage, whileHere } from '@/engine/client';
import { docOf } from '@/state/docs';
import { onEngine } from '@/state/events';
import { beforeLeaving } from '@/state/leaving';
import { useSession } from '@/state/session';
import { activeEnvironment } from '@/state/variables';
import { type Run, useDatasets } from './state';

const troubleOf = (error: unknown): DatasetTrouble => {
  const detail = error instanceof EngineError ? error.detail : null;
  const found = (detail as { trouble?: DatasetTrouble } | null)?.trouble;
  return found ?? { kind: 'other', message: errorMessage(error) };
};

function change(key: string, job: string, next: Partial<Run>): boolean {
  const run = useDatasets.getState().runs[key];
  if (run?.job !== job) return false;
  useDatasets.setState(({ runs }) => ({ runs: { ...runs, [key]: { ...run, ...next } } }));
  return true;
}

/** Bản đang sửa của dataset, để chạy được câu chưa lưu. */
const draftOfDataset = (id: string): DatasetDoc | undefined => {
  const doc = docOf(id)?.doc;
  return doc?.kind === 'dataset' ? doc : undefined;
};

const close = async (result: string | undefined) => {
  if (result) await call('dataset.close', { result }).catch(() => {});
};

// Kết quả là file tạm trên đĩa, nên tắt app hay tải lại cửa sổ thì bỏ luôn.
beforeLeaving(() => {
  const runs = Object.values(useDatasets.getState().runs);
  return Promise.all(runs.map(({ result }) => close(result)));
});

export async function runQuery(
  id: string,
  key: string,
  what: DatasetWhat,
  params: string[] = [],
  read?: string,
): Promise<void> {
  const before = useDatasets.getState().runs[key];
  if (before?.running) void call('dataset.cancel', { job: before.job }).catch(() => {});
  const job = crypto.randomUUID();
  const run: Run = { job, what, params, read, running: true, columns: [], rows: 0 };
  useDatasets.setState(({ runs }) => ({ runs: { ...runs, [key]: run } }));
  const isHere = whileHere();
  const doc = draftOfDataset(id);
  const environment = activeEnvironment();
  try {
    const answer = await call('dataset.query', {
      id,
      what,
      params,
      job,
      ...(doc ? { doc } : {}),
      ...(environment ? { environment } : {}),
    });
    void close(before?.result);
    // Phần còn lại có thể đã đếm xong trước khi câu trả lời đầu tiên về tới.
    const now = useDatasets.getState().runs[key];
    const kept = isHere() && now?.job === job;
    if (!kept) return void close(answer.result);
    change(key, job, {
      result: answer.result,
      columns: answer.columns,
      rows: Math.max(answer.rows, now.rows),
      running: now.running && !answer.done,
      elapsed: answer.elapsedMs,
      loading: undefined,
    });
  } catch (error) {
    void close(before?.result);
    change(key, job, { running: false, loading: undefined, trouble: troubleOf(error) });
  }
}

export function cancelRun(key: string): void {
  const run = useDatasets.getState().runs[key];
  if (run?.running) void call('dataset.cancel', { job: run.job }).catch(() => {});
}

/** Bỏ kết quả của những dataset không còn tab nào mở. */
export function dropRuns(open: Set<string>): void {
  const { runs } = useDatasets.getState();
  const kept = Object.entries(runs).filter(([key, run]) => {
    if (open.has(key.split('/')[0] ?? '')) return true;
    if (run.running) void call('dataset.cancel', { job: run.job }).catch(() => {});
    void close(run.result);
    return false;
  });
  if (kept.length < Object.keys(runs).length) {
    useDatasets.setState({ runs: Object.fromEntries(kept) });
  }
}

const keyOfJob = (job: string): string | undefined =>
  Object.entries(useDatasets.getState().runs).find(([, run]) => run.job === job)?.[0];

onEngine('queryProgress', ({ job, rows, done, trouble }) => {
  const key = keyOfJob(job);
  if (key) {
    change(key, job, {
      rows,
      running: !done,
      loading: undefined,
      ...(trouble ? { trouble } : {}),
    });
  }
});

onEngine('dataProgress', ({ job, source, done, total }) => {
  const key = keyOfJob(job);
  if (key) change(key, job, { loading: { source, done, total } });
});

useSession.subscribe(({ workspace }, before) => {
  if (workspace?.id === before.workspace?.id) return;
  useDatasets.setState({ picked: {}, drafts: {}, shapes: {}, runs: {}, unfolded: {}, lost: {} });
});
