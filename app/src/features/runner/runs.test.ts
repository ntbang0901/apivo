import { beforeEach, expect, it } from 'vitest';
import type { RunRow } from '@/engine/api';
import { fakeEngine } from '../../../tests/engine';
import { openedRun, runCounts, runEntry, runRow } from '../../../tests/runs';
import { openRun, readList, useRuns } from './runs';

beforeEach(() => useRuns.setState({ opened: {}, active: [], list: null }));

const progress = (run: number, rows: RunRow[]) => ({
  type: 'runProgress' as const,
  run,
  rows,
  counts: runCounts({ done: rows.length }),
  elapsed: 5,
  now: null,
});

it('dòng tới giữa lúc đang đọc không bị mất và không bị lặp', async () => {
  const running = runEntry(7, { state: 'running' });
  const engine = fakeEngine({
    'run.open': () => openedRun(7, { entry: running }),
    'run.rows': async ({ from }) => {
      if (from > 0) return [];
      // Phần ruột đọc xong hai dòng đầu rồi mới báo thêm, và dòng 1 nằm ở cả hai nơi.
      engine.emit(progress(7, [runRow(1), runRow(2)]));
      return [runRow(0), runRow(1)];
    },
  });
  engine.emit({ type: 'runStarted', entry: running });
  await openRun(7);
  const rows = () => useRuns.getState().opened[7]?.rows.map(({ seq }) => seq);
  expect(rows()).toEqual([0, 1, 2]);
  engine.emit(progress(7, [runRow(3)]));
  expect(rows()).toEqual([0, 1, 2, 3]);
  expect(useRuns.getState().active[0]?.elapsed).toBe(5);
});

it('chạy xong thì có phần tổng kết và không còn nằm trong những lần đang chạy', async () => {
  const running = runEntry(3, { state: 'running' });
  const ended = runEntry(3);
  let isOver = false;
  const summary = { times: null, buckets: [], slowest: [], problems: [] } as never;
  const engine = fakeEngine({
    'run.open': () =>
      isOver ? openedRun(3, { entry: ended, summary }) : openedRun(3, { entry: running }),
    'run.rows': () => [],
  });
  engine.emit({ type: 'runStarted', entry: running });
  await openRun(3);
  isOver = true;
  engine.emit({ type: 'runEnded', entry: ended });
  await expect.poll(() => useRuns.getState().opened[3]?.summary).toEqual(summary);
  expect(useRuns.getState().opened[3]?.entry.state).toBe('completed');
  expect(useRuns.getState().active).toEqual([]);
});

it('danh sách theo tin báo: mới lên đầu, xóa thì đọc lại', async () => {
  let list = [runEntry(2), runEntry(1)];
  const engine = fakeEngine({ 'run.list': () => list });
  await readList();
  engine.emit({ type: 'runStarted', entry: runEntry(5, { state: 'running' }) });
  const ids = () => useRuns.getState().list?.map(({ id }) => id);
  expect(ids()).toEqual([5, 2, 1]);
  list = [runEntry(5)];
  engine.emit({ type: 'runsChanged' });
  await expect.poll(ids).toEqual([5]);
});

it('lần chạy của monitor không lẫn vào những lần người dùng tự chạy', async () => {
  const engine = fakeEngine({ 'run.list': () => [runEntry(1)] });
  await readList();
  const watched = runEntry(2, { state: 'running', monitor: 'm1', trigger: 'schedule' });
  engine.emit({ type: 'runStarted', entry: watched });
  engine.emit({ type: 'runEnded', entry: { ...watched, state: 'completed' } });
  expect(useRuns.getState().list?.map(({ id }) => id)).toEqual([1]);
  expect(useRuns.getState().active).toEqual([]);
});
