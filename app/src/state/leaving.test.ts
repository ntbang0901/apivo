import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import { adoptPlatform, platform } from '@/platform';
import { beforeLeaving } from './farewell';
import { writeLater } from './later';
import { beforeLeaving as beforeClosing, saveBeforeLeaving } from './leaving';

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

test('một server không trả lời lời chào không giữ app mở mãi', async () => {
  saveBeforeLeaving();
  const goodbye = vi.fn(() => new Promise(() => {}));
  beforeLeaving(goodbye);
  const closed = vi.fn();
  void close().then(closed);
  await vi.advanceTimersByTimeAsync(1000);
  expect(goodbye).toHaveBeenCalledOnce();
  expect(closed).toHaveBeenCalledOnce();
});

test('trang bị tải lại thì gửi lại lần ghi mà trình duyệt vừa hủy', async () => {
  saveBeforeLeaving();
  const write = vi.fn(() => Promise.reject(new TypeError('Load failed')));
  writeLater('a', 100, write);
  await vi.advanceTimersByTimeAsync(200);
  expect(write).toHaveBeenCalledOnce();
  window.dispatchEvent(new Event('pagehide'));
  expect(write).toHaveBeenCalledTimes(2);
});

test('trang bị tải lại thì việc dọn dẹp vẫn được gọi, vì không ai báo trước cho app', () => {
  saveBeforeLeaving();
  const tidy = vi.fn(async () => {});
  beforeClosing(tidy);
  window.dispatchEvent(new Event('pagehide'));
  expect(tidy).toHaveBeenCalled();
});

test('rời cửa sổ là ghi luôn, vì tắt từ Dock không báo trước cho app', () => {
  saveBeforeLeaving();
  const write = vi.fn(async () => {});
  writeLater('a', 5000, write);
  window.dispatchEvent(new Event('blur'));
  expect(write).toHaveBeenCalledOnce();
});
