import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import { adoptPlatform, platform } from '@/platform';
import { fakeEngine } from '../../tests/engine';
import { fillWorld } from '../../tests/world';
import { blankRequest } from './blank';
import { beforeLeaving } from './farewell';
import { writeLater } from './later';
import { beforeLeaving as beforeClosing, saveBeforeLeaving } from './leaving';
import { sendRequest } from './send';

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

test('cửa sổ mất đi thì luồng đang nhận dừng lại, giữ phần đã có', async () => {
  const engine = fakeEngine({ 'request.send': () => new Promise<never>(() => {}) });
  fillWorld([{ id: 'a', doc: { kind: 'request', ...blankRequest() }, open: true }]);
  saveBeforeLeaving();
  void sendRequest('a');
  await vi.advanceTimersByTimeAsync(10);
  const send = engine.paramsOf('request.send')[0]?.send ?? '';
  const arrive = (done: boolean) =>
    engine.emit({
      type: 'receiving',
      status: 200,
      send,
      id: 'r',
      turn: 1,
      bytes: 9,
      events: 1,
      done,
    });
  // Lời chào của tính năng khác có thể treo, nên cửa sổ chỉ đóng sau khi đồng hồ chạy tiếp.
  const closed = async () => {
    const done = close();
    await vi.advanceTimersByTimeAsync(1000);
    await done;
  };
  arrive(false);
  await closed();
  expect(engine.paramsOf('request.stop')).toEqual([{ send }]);
  arrive(true);
  await closed();
  expect(engine.paramsOf('request.stop')).toHaveLength(1);
});
