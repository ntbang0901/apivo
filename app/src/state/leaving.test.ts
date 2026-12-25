import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import { adoptPlatform, platform } from '@/platform';
import { writeLater } from './later';
import { saveBeforeLeaving } from './leaving';

const original = { ...platform };
let close: () => Promise<void>;

beforeEach(() => {
  adoptPlatform({
    ...original,
    onClosing: (save) => {
      close = save;
    },
  });
  vi.useFakeTimers();
});
afterEach(() => {
  vi.useRealTimers();
  adoptPlatform(original);
});

test('đóng app thì ghi hết rồi mới tắt', async () => {
  saveBeforeLeaving();
  const write = vi.fn(async () => {});
  writeLater('a', 5000, write);
  await close();
  expect(write).toHaveBeenCalledOnce();
});

test('một lần ghi bị treo không giữ app mở mãi', async () => {
  saveBeforeLeaving();
  let finish = () => {};
  const stuck = new Promise<void>((done) => {
    finish = done;
  });
  writeLater('a', 5000, () => stuck);
  const closed = vi.fn();
  void close().then(closed);
  await vi.advanceTimersByTimeAsync(1000);
  expect(closed).not.toHaveBeenCalled();
  await vi.advanceTimersByTimeAsync(5000);
  expect(closed).toHaveBeenCalledOnce();
  finish();
});

test('rời cửa sổ là ghi luôn, vì tắt từ Dock không báo trước cho app', () => {
  saveBeforeLeaving();
  const write = vi.fn(async () => {});
  writeLater('a', 5000, write);
  window.dispatchEvent(new Event('blur'));
  expect(write).toHaveBeenCalledOnce();
});
