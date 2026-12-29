import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import { writeAgain, writeLater, writeNow } from './later';

const write = () => vi.fn(async () => {});

beforeEach(() => vi.useFakeTimers());
afterEach(() => vi.useRealTimers());

test('several changes in a row become one write, of the last work', () => {
  const [first, second, other] = [write(), write(), write()];
  writeLater('a', 100, first);
  vi.advanceTimersByTime(60);
  writeLater('a', 100, second);
  writeLater('b', 100, other);
  vi.advanceTimersByTime(100);
  expect(first).not.toHaveBeenCalled();
  expect(second).toHaveBeenCalledOnce();
  expect(other).toHaveBeenCalledOnce();
});

test('writeNow writes what is waiting at once and waits for the one in progress', async () => {
  const done: string[] = [];
  const slow = (name: string) => async () => {
    await new Promise((ready) => setTimeout(ready, 50));
    done.push(name);
  };
  writeLater('đang ghi', 10, slow('đang ghi'));
  vi.advanceTimersByTime(20);
  writeLater('còn chờ', 5000, slow('còn chờ'));
  const all = writeNow().then(() => done.push('xong'));
  await vi.advanceTimersByTimeAsync(60);
  await all;
  expect(done).toEqual(['đang ghi', 'còn chờ', 'xong']);
});

test('of two writes of one thing the later waits, so the old does not overwrite the new', async () => {
  const done: string[] = [];
  const slow = (name: string, ms: number) => async () => {
    await new Promise((ready) => setTimeout(ready, ms));
    done.push(name);
  };
  writeLater('a', 10, slow('cũ', 100));
  await vi.advanceTimersByTimeAsync(20);
  writeLater('a', 10, slow('mới', 1));
  await vi.advanceTimersByTimeAsync(200);
  expect(done).toEqual(['cũ', 'mới']);
});

test('a page about to go resends the write in progress too, only the newest', async () => {
  const slow = () => vi.fn(() => new Promise((ready) => setTimeout(ready, 1000)));
  const [halfDone, old, fresh, later] = [slow(), slow(), write(), write()];
  writeLater('dở', 10, halfDone);
  writeLater('a', 10, old);
  await vi.advanceTimersByTimeAsync(20);
  writeLater('a', 5000, fresh);
  writeLater('b', 5000, later);
  writeAgain();
  expect(halfDone).toHaveBeenCalledTimes(2);
  expect(old).toHaveBeenCalledOnce();
  expect(fresh).toHaveBeenCalledOnce();
  expect(later).toHaveBeenCalledOnce();
  await vi.runAllTimersAsync();
});

test('a failed write is retried on leaving, and not again after another failure', async () => {
  const run = vi.fn(async () => {
    throw new Error('mất liên lạc');
  });
  writeLater('a', 10, run);
  await vi.advanceTimersByTimeAsync(5000);
  expect(run).toHaveBeenCalledOnce();
  await writeNow();
  expect(run).toHaveBeenCalledTimes(2);
  await writeNow();
  expect(run).toHaveBeenCalledTimes(2);
});

test('a failed write is not retried when there is a newer one', async () => {
  const [old, fresh] = [vi.fn(() => Promise.reject(new Error('mất liên lạc'))), write()];
  writeLater('a', 10, old);
  await vi.advanceTimersByTimeAsync(20);
  writeLater('a', 10, fresh);
  await vi.advanceTimersByTimeAsync(20);
  await writeNow();
  writeAgain();
  expect(old).toHaveBeenCalledOnce();
  expect(fresh).toHaveBeenCalledOnce();
});

test('work arising after a write finishes is written too, and one failure blocks no other', async () => {
  const last = write();
  writeLater('a', 5000, async () => {
    writeLater('b', 5000, last);
    throw new Error('đĩa đầy');
  });
  await writeNow();
  expect(last).toHaveBeenCalledOnce();
});
