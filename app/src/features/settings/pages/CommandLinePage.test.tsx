import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, expect, test, vi } from 'vitest';
import type { CommandLineInfo } from '@/engine/api';
import { useTyping } from '@/features/parts/typeInTerminal';
import { platform } from '@/platform';
import { ToastHost } from '@/ui/toast';
import { fakeEngine } from '../../../../tests/engine';
import { fillWorld } from '../../../../tests/world';
import { useCommandLine } from '../commandLine';
import { CommandLinePage } from './CommandLinePage';

const PATH = '/nha/.local/bin/s1post';
const FIX = "printf '\\n%s\\n' 'export PATH=\"$HOME/.local/bin:$PATH\"' >> ~/.zshrc";

const info = (change: Partial<CommandLineInfo> = {}): CommandLineInfo => ({
  state: 'ready',
  path: PATH,
  target: null,
  reachable: true,
  fix: null,
  ...change,
});

beforeEach(() => {
  useCommandLine.setState(useCommandLine.getInitialState(), true);
  useTyping.setState({ command: '' });
  fillWorld();
});

const show = () =>
  render(
    <>
      <CommandLinePage />
      <ToastHost />
    </>,
  );
const button = (name: string) => screen.findByRole('button', { name });

test('chưa cài thì biết trước lệnh sẽ nằm ở đâu, bấm một lần là xong', async () => {
  const engine = fakeEngine({
    'commandLine.info': () => info({ state: 'absent' }),
    'commandLine.install': () => info(),
  });
  show();
  expect(await screen.findByText(/Will be placed at/)).toHaveTextContent(PATH);
  await userEvent.click(await button('Install'));
  expect(await screen.findByText(/^Installed at/)).toHaveTextContent(PATH);
  expect(await button('Remove')).toBeEnabled();
  expect(engine.paramsOf('commandLine.install')).toHaveLength(1);
});

test('terminal chưa tìm ở chỗ đó thì có sẵn lệnh sửa, chép được và gõ sẵn được', async () => {
  let reachable = false;
  fakeEngine({ 'commandLine.info': () => info({ reachable, fix: reachable ? null : FIX }) });
  const copy = vi.spyOn(platform, 'copy').mockResolvedValue();
  show();
  expect(await screen.findByText(FIX)).toBeVisible();
  await userEvent.click(await button('Copy this command'));
  expect(copy).toHaveBeenCalledWith(FIX);
  await userEvent.click(await button('Type it in the terminal'));
  expect(useTyping.getState().command).toBe(FIX);

  reachable = true;
  await userEvent.click(await button('Check again'));
  await waitFor(() => expect(screen.queryByText(FIX)).toBeNull());
  expect(screen.getByText(/^Installed at/)).toBeVisible();
});

test('lệnh cùng tên của người khác thì chỉ báo, không có nút nào đụng tới nó', async () => {
  fakeEngine({
    'commandLine.info': () => info({ state: 'foreign', path: '/nha/.cargo/bin/s1post' }),
  });
  show();
  expect(await screen.findByText(/didn't put it there/)).toHaveTextContent(
    '/nha/.cargo/bin/s1post',
  );
  expect(screen.queryByRole('button', { name: /^(Install|Remove|Update)$/ })).toBeNull();
});

test('lối tắt tới bản app khác thì nói rõ đang trỏ đâu và mời cập nhật', async () => {
  fakeEngine({
    'commandLine.info': () => info({ state: 'stale', target: '/Tải về/s1post.app' }),
    'commandLine.install': () => info(),
  });
  show();
  expect(await screen.findByText(/another copy of the app/)).toHaveTextContent(
    '/Tải về/s1post.app',
  );
  await userEvent.click(await button('Update'));
  expect(await screen.findByText(/^Installed at/)).toBeVisible();
});

test('gỡ xong vẫn lấy lại được', async () => {
  const engine = fakeEngine({
    'commandLine.info': () => info(),
    'commandLine.install': () => info(),
    'commandLine.remove': () => info({ state: 'absent' }),
  });
  show();
  await userEvent.click(await button('Remove'));
  expect(await button('Install')).toBeEnabled();
  await userEvent.click(await button('Undo'));
  expect(await button('Remove')).toBeEnabled();
  expect(engine.paramsOf('commandLine.install')).toHaveLength(1);
});

test('không cài được thì báo lý do và để thử lại', async () => {
  fakeEngine({
    'commandLine.info': () => info({ state: 'absent' }),
    'commandLine.install': () => Promise.reject(new Error('ổ đĩa chỉ cho đọc')),
  });
  show();
  await userEvent.click(await button('Install'));
  expect(await screen.findAllByText(/^Ổ đĩa chỉ cho đọc/)).not.toHaveLength(0);
  expect(await button('Install')).toBeEnabled();
});

test('bản không kèm lệnh thì nói vậy thay vì mời cài', async () => {
  fakeEngine();
  show();
  expect(
    await screen.findByText(/comes with no s1post command|doesn't come with an s1post command/),
  ).toBeVisible();
  expect(screen.queryByRole('button', { name: 'Install' })).toBeNull();
});

test('mở lại trang không khởi động shell của người dùng thêm lần nữa', async () => {
  const engine = fakeEngine({ 'commandLine.info': () => info() });
  const { unmount } = show();
  await button('Remove');
  unmount();
  show();
  await button('Remove');
  expect(engine.paramsOf('commandLine.info')).toHaveLength(1);
});
