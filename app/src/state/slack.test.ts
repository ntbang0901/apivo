import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import { onSlack, useSlack, watchSlack } from './slack';

let released = 0;
onSlack(() => released++);
let stop = () => {};

const hide = (hidden: boolean) => {
  Object.defineProperty(document, 'visibilityState', {
    configurable: true,
    get: () => (hidden ? 'hidden' : 'visible'),
  });
  document.dispatchEvent(new Event('visibilitychange'));
};

beforeEach(() => {
  vi.useFakeTimers();
  hide(false);
  released = 0;
  stop = watchSlack();
});

afterEach(() => {
  stop();
  vi.useRealTimers();
});

const minutes = (count: number) => vi.advanceTimersByTime(count * 60_000);

test('ba phút không đụng gì thì bỏ thứ lấy lại được, đụng vào là hết rảnh', () => {
  minutes(2);
  window.dispatchEvent(new Event('keydown'));
  minutes(2);
  expect(released).toBe(0);
  minutes(2);
  expect(released).toBe(1);
  expect(useSlack.getState().idle).toBe(true);
  window.dispatchEvent(new Event('pointerdown'));
  expect(useSlack.getState().idle).toBe(false);
});

test('cửa sổ bị che hay thu xuống thì không đợi lâu', () => {
  hide(true);
  vi.advanceTimersByTime(10_000);
  expect(released).toBe(1);
});

test('sang app khác một phút thì bỏ, quay lại ngay thì không', () => {
  window.dispatchEvent(new Event('blur'));
  vi.advanceTimersByTime(20_000);
  window.dispatchEvent(new Event('focus'));
  minutes(1.5);
  expect(released).toBe(0);
  window.dispatchEvent(new Event('blur'));
  minutes(1);
  expect(released).toBe(1);
});
