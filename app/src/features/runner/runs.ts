import { create } from 'zustand';
import type { OpenedRun, RunEntry, RunRow } from '@/engine/api';
import { call, currentWorkspace, whileHere } from '@/engine/client';
import { onEngine } from '@/state/events';
import { useSession } from '@/state/session';

/** A run open for viewing. */
export interface Loaded extends OpenedRun {
  /**
   * Every row by `seq`. The array grows in place, since copying 50,000 rows every 100 ms is too much;
   * `version` changes when it does.
   */
  rows: RunRow[];
  version: number;
  /** The running request, as a position in `items`. */
  now: number | null;
}

interface Runs {
  opened: Record<number, Loaded>;
  /** The runs in progress, earliest first. */
  active: RunEntry[];
  /** Every past run of the workspace, newest first. `null` until read. */
  list: RunEntry[] | null;
}

const NOTHING: Runs = { opened: {}, active: [], list: null };
export const useRuns = create<Runs>(() => NOTHING);

// Events of a workspace not being viewed do not arrive here, so coming back has to read from the start.
useSession.subscribe(({ workspace }, before) => {
  if (workspace?.id === before.workspace?.id) return;
  early.clear();
  useRuns.setState(NOTHING);
  if (workspace) void readList().catch(() => {});
});

const PAGE = 5000;

/** News of a run arriving before it was read. */
const early = new Map<number, RunRow[]>();
const reading = new Map<string, Promise<void>>();

/** Reads a run for viewing. Calling again once read does not read again. */
export function openRun(run: number): Promise<void> {
  if (useRuns.getState().opened[run]) return Promise.resolve();
  const key = `${currentWorkspace()} ${run}`;
  const known = reading.get(key);
  if (known) return known;
  const work = read(run).finally(() => {
    reading.delete(key);
    early.delete(run);
  });
  reading.set(key, work);
  return work;
}

async function read(run: number): Promise<void> {
  const isHere = whileHere();
  // From here rows arriving by event are kept, so none slips between two reads.
  early.set(run, []);
  const opened = await call('run.open', { run });
  const rows = await readRows(run, 0);
  if (!isHere()) return;
  place(rows, early.get(run) ?? []);
  const live = useRuns.getState().active.find(({ id }) => id === run);
  useRuns.setState((runs) => ({
    opened: {
      ...runs.opened,
      [run]: { ...opened, entry: live ?? opened.entry, rows, version: 0, now: null },
    },
  }));
  // The run may finish during the read, and then what was read lacks the summary.
  if (opened.entry.state === 'running' && !live) await refresh(run);
}

/** Rows from `from`, each at its own `seq`. */
async function readRows(run: number, from: number): Promise<RunRow[]> {
  const rows: RunRow[] = [];
  for (let next = from; ; ) {
    const page = await call('run.rows', { run, from: next, limit: PAGE });
    place(rows, page);
    if (page.length < PAGE) return rows;
    next = rows.length;
  }
}

function place(rows: RunRow[], added: RunRow[]): void {
  for (const row of added) rows[row.seq] = row;
}

const change = (run: number, next: (loaded: Loaded) => Partial<Loaded>) =>
  useRuns.setState(({ opened }) => {
    const loaded = opened[run];
    return loaded ? { opened: { ...opened, [run]: { ...loaded, ...next(loaded) } } } : {};
  });

/** Reads the summary and the missing rows again. */
async function refresh(run: number): Promise<void> {
  const isHere = whileHere();
  const opened = await call('run.open', { run }).catch(() => null);
  if (!opened || !isHere()) return;
  const loaded = useRuns.getState().opened[run];
  const from = loaded?.rows.length ?? 0;
  const rest = await readRows(run, from).catch(() => []);
  if (!isHere()) return;
  change(run, ({ rows, version }) => {
    // This array has holes at `seq` not yet present, and `forEach` skips holes.
    rest.forEach((row) => {
      rows[row.seq] = row;
    });
    return { ...opened, now: null, version: version + 1 };
  });
}

/** Drops what was read of this run, so memory does not grow forever. */
export function closeRun(run: number): void {
  useRuns.setState(({ opened }) => {
    const { [run]: _, ...rest } = opened;
    return { opened: rest };
  });
}

let asked = 0;

export async function readList(): Promise<void> {
  const mine = ++asked;
  const isHere = whileHere();
  const list = await call('run.list');
  if (mine !== asked || !isHere()) return;
  useRuns.setState({ list, active: list.filter(({ state }) => state === 'running').reverse() });
}

const isListed = () => useRuns.getState().list !== null;
const update = (list: RunEntry[], entry: RunEntry) =>
  list.map((one) => (one.id === entry.id ? entry : one));

onEngine('runStarted', ({ entry }) => {
  // Monitor runs are viewed in their monitor, not mixed with the user's own.
  if (entry.monitor) return;
  useRuns.setState(({ active, list }) => ({
    active: [...active.filter(({ id }) => id !== entry.id), entry],
    list: list && [entry, ...list.filter(({ id }) => id !== entry.id)],
  }));
});

onEngine('runProgress', ({ run, rows, counts, elapsed, now }) => {
  early.get(run)?.push(...rows);
  const grow = (entry: RunEntry) => (entry.id === run ? { ...entry, counts, elapsed } : entry);
  useRuns.setState(({ active, list, opened }) => {
    const loaded = opened[run];
    if (loaded) place(loaded.rows, rows);
    return {
      active: active.map(grow),
      list: list?.map(grow) ?? null,
      opened: loaded
        ? {
            ...opened,
            [run]: { ...loaded, entry: grow(loaded.entry), now, version: loaded.version + 1 },
          }
        : opened,
    };
  });
});

onEngine('runEnded', ({ entry }) => {
  useRuns.setState(({ active, list }) => ({
    active: active.filter(({ id }) => id !== entry.id),
    list: list && update(list, entry),
  }));
  change(entry.id, () => ({ entry, now: null }));
  if (useRuns.getState().opened[entry.id]) void refresh(entry.id);
});

onEngine('runsChanged', () => {
  if (isListed()) void readList().catch(() => {});
});
onEngine('resync', () => {
  if (isListed()) void readList().catch(() => {});
  for (const run of Object.keys(useRuns.getState().opened)) void refresh(Number(run));
});
