import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import { writeAgain, writeLater, writeNow } from './later';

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

test('hai lần ghi cùng một thứ thì lần sau đợi lần trước, để bản cũ không đè lên bản mới', async () => {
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

test('trang sắp mất thì gửi lại cả lần đang ghi dở, và chỉ gửi bản mới nhất', async () => {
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

test('lần ghi hỏng được thử lại lúc rời đi, hỏng nữa thì thôi', async () => {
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

test('lần ghi hỏng không được thử lại khi đã có bản mới hơn', async () => {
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

test('ghi xong mới sinh thêm việc thì việc đó cũng được ghi, và một lần hỏng không chặn lần khác', async () => {
  const last = write();
  writeLater('a', 5000, async () => {
    writeLater('b', 5000, last);
    throw new Error('đĩa đầy');
  });
  await writeNow();
  expect(last).toHaveBeenCalledOnce();
});
