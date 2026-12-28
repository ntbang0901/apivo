import { act, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import type { LoginStep, LoginView } from '@/engine/api';
import { adoptPlatform, platform } from '@/platform';
import { blankRequest } from '@/state/blank';
import { DialogHost } from '@/ui/dialogs';
import { type FakeEngine, fakeEngine } from '../../../tests/engine';
import { fillWorld } from '../../../tests/world';
import { logIn } from './login';

const request = { doc: blankRequest() };
const browser = { type: 'browser', url: 'https://login.example.com/a', listens: true } as const;
const original = { ...platform };
let engine: FakeEngine;
let step: LoginStep;
let opened: string[];

const view = (id: string, more: Partial<LoginView> = {}): LoginView => ({
  id,
  state: 'waiting',
  step,
  until: Date.now() + 300_000,
  notice: null,
  error: null,
  token: null,
  ...more,
});
const report = (more: Partial<LoginView>) =>
  act(() => engine.emit({ type: 'loginChanged', login: view('a', { step: null, ...more }) }));

beforeEach(() => {
  step = { ...browser, callback: 'http://127.0.0.1:8017/callback' };
  opened = [];
  adoptPlatform({ ...original, openExternal: async (url) => void opened.push(url) });
  engine = fakeEngine({ 'login.begin': ({ login }) => view(login) });
  fillWorld();
  render(<DialogHost />);
});
afterEach(() => {
  adoptPlatform({ ...original, openAuthWindow: undefined } as never);
});

test('mở trình duyệt, chờ, rồi tự đóng khi có token', async () => {
  const done = logIn(request, 'a');
  expect(await screen.findByText('Waiting for you to sign in')).toBeVisible();
  expect(opened).toEqual(['https://login.example.com/a']);
  report({ state: 'exchanging' });
  expect(screen.getByText('Signed in, getting the token')).toBeVisible();
  report({ state: 'done' });
  expect((await done).state).toBe('done');
  await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
});

test('hủy thì báo cho phần ruột và không coi là lỗi', async () => {
  const done = logIn(request, 'a');
  await userEvent.click(await screen.findByRole('button', { name: 'Cancel' }));
  expect(await done).toMatchObject({ state: 'cancelled', error: null });
  expect(engine.paramsOf('login.cancel')).toEqual([{ login: 'a' }]);
});

test('bấm ra ngoài không làm mất lần đăng nhập, đóng xong thì phím về lại nút đã bấm', async () => {
  const from = document.body.appendChild(document.createElement('button'));
  from.focus();
  const done = logIn(request, 'a');
  // Bấm đúp vào nút lấy token thì cú thứ hai rơi vào nền của hộp thoại.
  await screen.findByRole('dialog');
  await userEvent.click(document.body);
  expect(screen.getByRole('dialog')).toBeVisible();
  from.disabled = true;
  await userEvent.keyboard('{Escape}');
  expect((await done).state).toBe('cancelled');
  from.disabled = false;
  await waitFor(() => expect(from).toHaveFocus());
  from.remove();
});

test('quá giờ hay nhà cung cấp từ chối thì nói lý do và cho làm lại', async () => {
  const done = logIn(request, 'a');
  await screen.findByRole('dialog');
  report({ state: 'failed', error: 'đã chờ 5 phút mà chưa thấy ai đăng nhập' });
  expect(screen.getByText('Đã chờ 5 phút mà chưa thấy ai đăng nhập')).toBeVisible();
  await userEvent.click(screen.getByRole('button', { name: 'Sign in again' }));
  await waitFor(() => expect(engine.paramsOf('login.begin')).toHaveLength(2));
  await userEvent.click(await screen.findByRole('button', { name: 'Cancel' }));
  expect((await done).state).toBe('cancelled');
});

test('có cửa sổ đăng nhập riêng thì bắt địa chỉ ở đó, không mở trình duyệt', async () => {
  step = { ...browser, listens: false, callback: 'https://cong-ty.example.com/xong' };
  const back = 'https://cong-ty.example.com/xong?code=1&state=2';
  const openAuthWindow = vi.fn(async () => back);
  adoptPlatform({ ...platform, openAuthWindow });
  const done = logIn(request, 'a');
  expect(await screen.findByText(/Sign in using the window that just opened/)).toBeVisible();
  expect(openAuthWindow).toHaveBeenCalledWith({ url: browser.url, callback: step.callback });
  await waitFor(() =>
    expect(engine.paramsOf('login.answer')).toEqual([{ login: 'a', address: back }]),
  );
  expect(opened).toEqual([]);
  report({ state: 'done' });
  await done;
});

test('trang xác nhận mã thiết bị không phải trang web thì không mở', async () => {
  step = { type: 'device', code: 'WDJB-MJHT', page: 'javascript:alert(1)', filledPage: null };
  const done = logIn(request, 'a');
  expect(await screen.findByLabelText('Device code')).toHaveTextContent('WDJB-MJHT');
  await userEvent.click(screen.getByRole('button', { name: 'Open the sign-in page' }));
  expect(opened).toEqual([]);
  await userEvent.click(screen.getByRole('button', { name: 'Cancel' }));
  await done;
});
