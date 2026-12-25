import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import { writeLater, writeNow } from './later';

const write = () => vi.fn(async () => {});

beforeEach(() => vi.useFakeTimers());
afterEach(() => vi.useRealTimers());

test('nhiều lần đổi liền nhau chỉ thành một lần ghi, bằng việc sau cùng', () => {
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

test('writeNow ghi ngay những gì còn chờ và đợi cả lần đang ghi dở', async () => {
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

test('ghi xong mới sinh thêm việc thì việc đó cũng được ghi, và một lần hỏng không chặn lần khác', async () => {
  const last = write();
  writeLater('a', 5000, async () => {
    writeLater('b', 5000, last);
    throw new Error('đĩa đầy');
  });
  await writeNow();
  expect(last).toHaveBeenCalledOnce();
});
