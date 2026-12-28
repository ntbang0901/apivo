import { render, screen } from '@testing-library/react';
import { createElement } from 'react';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import { EngineError } from '@/engine/client';
import { adoptPlatform, platform } from '@/platform';
import { ToastHost } from '@/ui/toast';
import { type FakeEngine, fakeEngine } from '../../tests/engine';
import { appInfo } from '../../tests/world';
import { report, showLog, watchMishaps } from './mishaps';
import { useSession } from './session';

let engine: FakeEngine;
let stop: () => void;

const reports = () => engine.paramsOf('app.report');
const fail = (error: unknown) =>
  window.dispatchEvent(new ErrorEvent('error', { error, message: String(error) }));
const reject = (reason: unknown) =>
  window.dispatchEvent(Object.assign(new Event('unhandledrejection'), { reason }));

beforeEach(() => {
  engine = fakeEngine();
  stop = watchMishaps();
  render(createElement(ToastHost));
});
afterEach(() => stop());

test('lỗi không ai đón được ghi vào nhật ký, và người dùng biết là có chuyện', async () => {
  fail(new TypeError('hỏng'));
  expect(reports()).toEqual([
    expect.objectContaining({ place: 'window', name: 'TypeError', message: 'hỏng' }),
  ]);
  expect((await screen.findAllByText('The app ran into an error')).length).toBeGreaterThan(0);
});

test('một lỗi lặp mãi chỉ ghi một lần', () => {
  for (let i = 0; i < 50; i++) fail(new TypeError('lặp'));
  expect(reports()).toHaveLength(1);
  for (let i = 0; i < 200; i++) fail(new TypeError(`mỗi lần một khác ${i}`));
  expect(reports().length).toBeLessThan(60);
});

test('lời từ chối của phần ruột mà không ai đón thì hiện đúng lời đó', async () => {
  reject(new EngineError({ code: 'refused', message: 'ổ đĩa đã đầy', detail: null }));
  expect((await screen.findAllByText('Ổ đĩa đã đầy')).length).toBeGreaterThan(0);
});

test('trình duyệt dời việc đo kích thước thì không phải lỗi', () => {
  window.dispatchEvent(
    new ErrorEvent('error', {
      message: 'ResizeObserver loop completed with undelivered notifications.',
    }),
  );
  expect(reports()).toEqual([]);
});

test('không ghi được nhật ký thì cũng không sinh thêm lỗi mới', async () => {
  fakeEngine({ 'app.report': () => Promise.reject(new Error('mất kết nối')) });
  const unhandled = vi.fn();
  window.addEventListener('unhandledrejection', unhandled);
  report('tab:item', new Error('hỏng'));
  await new Promise((done) => setTimeout(done, 20));
  expect(unhandled).not.toHaveBeenCalled();
  window.removeEventListener('unhandledrejection', unhandled);
});

test('mở nhật ký là chỉ ra đúng file đó', () => {
  const original = { ...platform };
  const reveal = vi.fn(async () => {});
  adoptPlatform({ ...original, reveal });
  useSession.setState({ app: appInfo });
  showLog();
  expect(reveal).toHaveBeenCalledWith(appInfo.logFile);
  adoptPlatform(original);
});
