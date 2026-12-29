import type { DatasetDoc, DatasetTrouble, DatasetWhat, SourceDoc } from '@/engine/api';
import { call, EngineError, errorMessage, whileHere } from '@/engine/client';
import { docOf } from '@/state/docs';
import { onEngine } from '@/state/events';
import { beforeLeaving } from '@/state/leaving';
import { useSession } from '@/state/session';
import { activeEnvironment } from '@/state/variables';
import { fillSource, type Run, rowsOf, runKey, useDatasets } from './state';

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

/** The edited version of the dataset, so unsaved queries can run. */
const draftOfDataset = (id: string): DatasetDoc | undefined => {
  const doc = docOf(id)?.doc;
  return doc?.kind === 'dataset' ? doc : undefined;
};

const close = async (result: string | undefined) => {
  if (result) await call('dataset.close', { result }).catch(() => {});
};

const closeAll = (run: Run) => Promise.all([close(run.result), close(run.before?.result)]);

// Results are temporary files on disk, so closing the app or reloading the window drops them.
beforeLeaving(() => Promise.all(Object.values(useDatasets.getState().runs).map(closeAll)));

/** Records a new run at `key`. The previous table stays until this run has something to show. */
function begin(key: string, next: Pick<Run, 'what' | 'params' | 'read'>): string {
  const last = useDatasets.getState().runs[key];
  if (last?.running) void call('dataset.cancel', { job: last.job }).catch(() => {});
  const job = crypto.randomUUID();
  const before = last && rowsOf(last);
  const run: Run = { ...next, job, running: true, columns: [], rows: 0, before };
  useDatasets.setState(({ runs }) => ({ runs: { ...runs, [key]: run } }));
  return job;
}

/** Done, with a new result or a message. `false` when this slot belongs to another run now. */
function finish(key: string, job: string, next: Partial<Run>): boolean {
  const before = useDatasets.getState().runs[key]?.before;
  if (!change(key, job, { ...next, loading: undefined, before: undefined })) return false;
  void close(before?.result);
  return true;
}

const fail = (key: string, job: string, error: unknown) =>
  finish(key, job, { running: false, trouble: troubleOf(error) });

export async function runQuery(
  id: string,
  key: string,
  what: DatasetWhat,
  params: string[] = [],
  read?: string,
): Promise<void> {
  const job = begin(key, { what, params, read });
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
    // The rest may finish counting before the first answer arrives.
    const now = useDatasets.getState().runs[key];
    const kept =
      isHere() &&
      now?.job === job &&
      finish(key, job, {
        result: answer.result,
        columns: answer.columns,
        rows: Math.max(answer.rows, now.rows),
        running: now.running && !answer.done,
        elapsed: answer.elapsedMs,
      });
    if (!kept) await close(answer.result);
  } catch (error) {
    fail(key, job, error);
  }
}

/** Reads a source's file again even if it looks unchanged, then shows the new data. */
export async function reloadSource(id: string, source: SourceDoc, read: string): Promise<void> {
  const key = runKey(id, { kind: 'source', id: source.id });
  const what = { view: source.id };
  const job = begin(key, { what, params: [], read });
  const isHere = whileHere();
  const doc = draftOfDataset(id);
  try {
    const shape = await call('dataset.load', {
      id,
      source: source.id,
      fresh: true,
      job,
      ...(doc ? { doc } : {}),
    });
    if (!isHere()) return;
    fillSource(id, shape);
    if (useDatasets.getState().runs[key]?.job === job) await runQuery(id, key, what, [], read);
  } catch (error) {
    fail(key, job, error);
  }
}

export function cancelRun(key: string): void {
  const run = useDatasets.getState().runs[key];
  if (run?.running) void call('dataset.cancel', { job: run.job }).catch(() => {});
}

/** Drops results of datasets no tab has open. */
export function dropRuns(open: Set<string>): void {
  const { runs } = useDatasets.getState();
  const kept = Object.entries(runs).filter(([key, run]) => {
    if (open.has(key.split('/')[0] ?? '')) return true;
    if (run.running) void call('dataset.cancel', { job: run.job }).catch(() => {});
    void closeAll(run);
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
  dropRuns(new Set());
  useDatasets.setState({ shapes: {}, unfolded: {}, lost: {} });
});
