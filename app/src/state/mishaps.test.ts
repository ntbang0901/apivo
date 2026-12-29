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

test('an uncaught error is logged, and the user learns something happened', async () => {
  fail(new TypeError('hỏng'));
  expect(reports()).toEqual([
    expect.objectContaining({ place: 'window', name: 'TypeError', message: 'hỏng' }),
  ]);
  expect((await screen.findAllByText('The app ran into an error')).length).toBeGreaterThan(0);
});

test('a repeating error is logged once', () => {
  for (let i = 0; i < 50; i++) fail(new TypeError('lặp'));
  expect(reports()).toHaveLength(1);
  for (let i = 0; i < 200; i++) fail(new TypeError(`mỗi lần một khác ${i}`));
  expect(reports().length).toBeLessThan(60);
});

test('an engine refusal nobody catches shows its own words', async () => {
  reject(new EngineError({ code: 'refused', message: 'ổ đĩa đã đầy', detail: null }));
  expect((await screen.findAllByText('Ổ đĩa đã đầy')).length).toBeGreaterThan(0);
});

test('the browser postponing a size measurement is not an error', () => {
  window.dispatchEvent(
    new ErrorEvent('error', {
      message: 'ResizeObserver loop completed with undelivered notifications.',
    }),
  );
  expect(reports()).toEqual([]);
});

test('failing to write the log creates no new error', async () => {
  fakeEngine({ 'app.report': () => Promise.reject(new Error('mất kết nối')) });
  const unhandled = vi.fn();
  window.addEventListener('unhandledrejection', unhandled);
  report('tab:item', new Error('hỏng'));
  await new Promise((done) => setTimeout(done, 20));
  expect(unhandled).not.toHaveBeenCalled();
  window.removeEventListener('unhandledrejection', unhandled);
});

test('opening the log points at that very file', () => {
  const original = { ...platform };
  const reveal = vi.fn(async () => {});
  adoptPlatform({ ...original, reveal });
  useSession.setState({ app: appInfo });
  showLog();
  expect(reveal).toHaveBeenCalledWith(appInfo.logFile);
  adoptPlatform(original);
});
