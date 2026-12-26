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
  expect(await screen.findByText(/Sẽ đặt ở/)).toHaveTextContent(PATH);
  await userEvent.click(await button('Cài'));
  expect(await screen.findByText(/^Đã cài ở/)).toHaveTextContent(PATH);
  expect(await button('Gỡ')).toBeEnabled();
  expect(engine.paramsOf('commandLine.install')).toHaveLength(1);
});

test('terminal chưa tìm ở chỗ đó thì có sẵn lệnh sửa, chép được và gõ sẵn được', async () => {
  let reachable = false;
  fakeEngine({ 'commandLine.info': () => info({ reachable, fix: reachable ? null : FIX }) });
  const copy = vi.spyOn(platform, 'copy').mockResolvedValue();
  show();
  expect(await screen.findByText(FIX)).toBeVisible();
  await userEvent.click(await button('Sao chép lệnh sửa'));
  expect(copy).toHaveBeenCalledWith(FIX);
  await userEvent.click(await button('Gõ sẵn vào terminal'));
  expect(useTyping.getState().command).toBe(FIX);

  reachable = true;
  await userEvent.click(await button('Kiểm tra lại'));
  await waitFor(() => expect(screen.queryByText(FIX)).toBeNull());
  expect(screen.getByText(/^Đã cài ở/)).toBeVisible();
});

test('lệnh cùng tên của người khác thì chỉ báo, không có nút nào đụng tới nó', async () => {
  fakeEngine({
    'commandLine.info': () => info({ state: 'foreign', path: '/nha/.cargo/bin/s1post' }),
  });
  show();
  expect(await screen.findByText(/không phải do app đặt/)).toHaveTextContent(
    '/nha/.cargo/bin/s1post',
  );
  expect(screen.queryByRole('button', { name: /^(Cài|Gỡ|Cập nhật)$/ })).toBeNull();
});

test('lối tắt tới bản app khác thì nói rõ đang trỏ đâu và mời cập nhật', async () => {
  fakeEngine({
    'commandLine.info': () => info({ state: 'stale', target: '/Tải về/s1post.app' }),
    'commandLine.install': () => info(),
  });
  show();
  expect(await screen.findByText(/bản app khác/)).toHaveTextContent('/Tải về/s1post.app');
  await userEvent.click(await button('Cập nhật'));
  expect(await screen.findByText(/^Đã cài ở/)).toBeVisible();
});

test('gỡ xong vẫn lấy lại được', async () => {
  const engine = fakeEngine({
    'commandLine.info': () => info(),
    'commandLine.install': () => info(),
    'commandLine.remove': () => info({ state: 'absent' }),
  });
  show();
  await userEvent.click(await button('Gỡ'));
  expect(await button('Cài')).toBeEnabled();
  await userEvent.click(await button('Hoàn tác'));
  expect(await button('Gỡ')).toBeEnabled();
  expect(engine.paramsOf('commandLine.install')).toHaveLength(1);
});

test('không cài được thì báo lý do và để thử lại', async () => {
  fakeEngine({
    'commandLine.info': () => info({ state: 'absent' }),
    'commandLine.install': () => Promise.reject(new Error('ổ đĩa chỉ cho đọc')),
  });
  show();
  await userEvent.click(await button('Cài'));
  expect(await screen.findAllByText(/^Ổ đĩa chỉ cho đọc/)).not.toHaveLength(0);
  expect(await button('Cài')).toBeEnabled();
});

test('bản không kèm lệnh thì nói vậy thay vì mời cài', async () => {
  fakeEngine();
  show();
  expect(await screen.findByText(/không kèm lệnh s1post/)).toBeVisible();
  expect(screen.queryByRole('button', { name: 'Cài' })).toBeNull();
});

test('mở lại trang không khởi động shell của người dùng thêm lần nữa', async () => {
  const engine = fakeEngine({ 'commandLine.info': () => info() });
  const { unmount } = show();
  await button('Gỡ');
  unmount();
  show();
  await button('Gỡ');
  expect(engine.paramsOf('commandLine.info')).toHaveLength(1);
});
