import { create } from 'zustand';
import type { OpenedRun, RunEntry, RunRow } from '@/engine/api';
import { call, currentWorkspace, whileHere } from '@/engine/client';
import { onEngine } from '@/state/events';
import { useSession } from '@/state/session';

/** Một lần chạy đang mở để xem. */
export interface Loaded extends OpenedRun {
  /**
   * Mọi dòng theo `seq`. Mảng này lớn dần tại chỗ, vì chép lại 50.000 dòng sau mỗi 100 ms là quá
   * nhiều; `version` đổi mỗi khi nó đổi.
   */
  rows: RunRow[];
  version: number;
  /** Request đang chạy, là vị trí trong `items`. */
  now: number | null;
}

interface Runs {
  opened: Record<number, Loaded>;
  /** Các lần đang chạy, cái bắt đầu trước đứng trước. */
  active: RunEntry[];
  /** Mọi lần đã chạy của workspace, mới đứng trước. `null` khi chưa đọc. */
  list: RunEntry[] | null;
}

const NOTHING: Runs = { opened: {}, active: [], list: null };
export const useRuns = create<Runs>(() => NOTHING);

// Tin của workspace không còn xem thì không tới đây, nên quay lại phải đọc từ đầu.
useSession.subscribe(({ workspace }, before) => {
  if (workspace?.id === before.workspace?.id) return;
  early.clear();
  useRuns.setState(NOTHING);
  if (workspace) void readList().catch(() => {});
});

const PAGE = 5000;

/** Tin về lần chạy tới trước khi đọc xong nó. */
const early = new Map<number, RunRow[]>();
const reading = new Map<string, Promise<void>>();

/** Đọc một lần chạy để xem. Gọi lại khi đã có thì không đọc nữa. */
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
  // Từ đây các dòng mới tới qua tin báo được giữ lại, nên không có dòng nào lọt giữa hai lượt đọc.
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
  // Lần chạy có thể vừa xong trong lúc đọc, lúc đó bản vừa đọc còn thiếu phần tổng kết.
  if (opened.entry.state === 'running' && !live) await refresh(run);
}

/** Các dòng từ `from`, mỗi dòng nằm ở đúng `seq` của nó. */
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

/** Đọc lại phần tổng kết và những dòng còn thiếu. */
async function refresh(run: number): Promise<void> {
  const isHere = whileHere();
  const opened = await call('run.open', { run }).catch(() => null);
  if (!opened || !isHere()) return;
  const loaded = useRuns.getState().opened[run];
  const from = loaded?.rows.length ?? 0;
  const rest = await readRows(run, from).catch(() => []);
  if (!isHere()) return;
  change(run, ({ rows, version }) => {
    // Mảng này trống ở những `seq` đã có, và `forEach` bỏ qua chỗ trống.
    rest.forEach((row) => {
      rows[row.seq] = row;
    });
    return { ...opened, now: null, version: version + 1 };
  });
}

/** Bỏ những gì đã đọc của lần chạy này, để bộ nhớ không lớn mãi. */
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
  // Lần chạy của monitor xem ở monitor của nó, không lẫn vào những lần người dùng tự chạy.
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
