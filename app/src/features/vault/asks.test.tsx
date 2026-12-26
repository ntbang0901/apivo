import { act, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, it } from 'vitest';
import type { Ask } from '@/engine/api';
import { showAsks, useAsks } from '@/state/asks';
import { useVault } from '@/state/vault';
import { DialogHost } from '@/ui/dialogs';
import { type FakeVault, fakeVault, OPEN, PASSWORD, vaultItem } from '../../../tests/vault';
import { fillWorld } from '../../../tests/world';
import { listenForAsks } from './asks';
import { askToUnlock } from './unlock';

listenForAsks();
let vault: FakeVault;

const script = (id: number, change: object = {}): Ask => ({
  id,
  run: null,
  about: {
    type: 'script',
    owner: 'Thanh toán',
    single: false,
    place: 'Tạo đơn',
    source: "const key = await pm.vault.get('Khóa');",
    phase: 'beforeRequest',
    request: 'Tạo đơn',
    action: 'read',
    names: ['Khóa'],
    changed: false,
    ...change,
  },
});
const ask = (ask: Ask) => act(async () => vault.emit({ type: 'asked', ask }));
const answers = () => vault.paramsOf('asks.answer');
const dismiss = async () => {
  await userEvent.keyboard('{Escape}');
  await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
};
const question = () => screen.findByRole('dialog', { name: 'Cho script dùng két?' });

function start(...args: Parameters<typeof fakeVault>) {
  vault = fakeVault(...args);
  fillWorld();
  render(<DialogHost />);
}

it('nói rõ script nào muốn mục nào, và Enter lỡ tay là từ chối', async () => {
  start([vaultItem('Khóa')]);
  await ask(script(1));
  expect(await question()).toHaveTextContent('đọc “Khóa”');
  expect(await question()).toHaveTextContent('Tạo đơn, phần trước khi gửi');
  await waitFor(() => expect(screen.getByRole('button', { name: 'Từ chối' })).toHaveFocus());
  await userEvent.keyboard('{Enter}');
  await waitFor(() => expect(answers()).toEqual([{ id: 1, answer: 'deny' }]));
});

it('đóng hộp cũng là từ chối', async () => {
  start([vaultItem('Khóa')]);
  await ask(script(2));
  await question();
  await userEvent.keyboard('{Escape}');
  await waitFor(() => expect(answers()).toEqual([{ id: 2, answer: 'deny' }]));
});

it('nhiều câu hỏi thì hỏi lần lượt, mỗi câu một lần', async () => {
  start([vaultItem('Khóa')]);
  await ask(script(3));
  await ask(script(3));
  await ask(script(4, { names: ['Token'], action: 'write' }));
  expect(await question()).toHaveTextContent('đọc “Khóa”');
  await userEvent.click(screen.getByRole('button', { name: 'Cho phép lần này' }));
  await waitFor(async () => expect(await question()).toHaveTextContent('ghi vào “Token”'));
  await userEvent.click(screen.getByRole('button', { name: 'Luôn cho phép với collection này' }));
  await waitFor(() =>
    expect(answers()).toEqual([
      { id: 3, answer: 'once' },
      { id: 4, answer: 'always' },
    ]),
  );
});

it('lần gửi đã thôi thì cất câu hỏi đi và không trả lời thay', async () => {
  start([vaultItem('Khóa')]);
  await ask(script(5));
  await question();
  await act(async () => vault.emit({ type: 'askClosed', id: 5 }));
  await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
  expect(answers()).toEqual([]);
});

it('đọc được script ngay trong câu hỏi', async () => {
  start([vaultItem('Khóa')]);
  await ask(script(11));
  expect(await question()).not.toHaveTextContent('pm.vault.get');
  await userEvent.click(screen.getByText('Xem script'));
  expect(await screen.findByRole('textbox', { name: 'Nội dung script' })).toHaveTextContent(
    "pm.vault.get('Khóa')",
  );
  await dismiss();
});

it('script mới có hoặc bị sửa ở ngoài app thì nói ra và mở sẵn script', async () => {
  start([vaultItem('Khóa')]);
  await ask(script(6, { changed: true }));
  expect(await question()).toHaveTextContent('mới có hoặc bị sửa ở ngoài app');
  expect(await screen.findByRole('textbox', { name: 'Nội dung script' })).toHaveTextContent(
    'pm.vault.get',
  );
  await dismiss();
});

it('nhiều request cùng đợi két thì chỉ hỏi mật khẩu một lần', async () => {
  start([vaultItem('Khóa')], { password: true, locked: true });
  await ask({ id: 7, run: null, about: { type: 'unlock', name: 'Khóa' } });
  await ask({ id: 8, run: null, about: { type: 'unlock', name: 'Khóa' } });
  await userEvent.type(await screen.findByLabelText('Mật khẩu của két'), `${PASSWORD}{Enter}`);
  await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
  expect(vault.paramsOf('vault.unlock')).toHaveLength(1);
  await waitFor(() =>
    expect(answers()).toEqual([
      { id: 7, answer: 'once' },
      { id: 8, answer: 'once' },
    ]),
  );
});

it('câu hỏi tới trước tin két vừa khóa thì vẫn hỏi mật khẩu', async () => {
  start([vaultItem('Khóa')], { password: true, locked: true });
  act(() => useVault.setState({ state: { ...OPEN, password: true } }));
  await ask({ id: 12, run: null, about: { type: 'unlock', name: 'Khóa' } });
  await userEvent.type(await screen.findByLabelText('Mật khẩu của két'), `${PASSWORD}{Enter}`);
  await waitFor(() => expect(answers()).toEqual([{ id: 12, answer: 'once' }]));
});

it('két mở ra đúng lúc câu hỏi đang tới thì request vẫn được đi tiếp', async () => {
  start([vaultItem('Khóa')], { password: true, locked: false });
  await ask({ id: 13, run: null, about: { type: 'unlock', name: 'Khóa' } });
  await waitFor(() => expect(answers()).toEqual([{ id: 13, answer: 'once' }]));
  expect(screen.queryByRole('dialog')).toBeNull();
});

it('hủy lần gửi thì hộp mở khóa của nó biến mất, còn hộp người dùng tự mở thì ở lại', async () => {
  start([vaultItem('Khóa')], { password: true, locked: true });
  await ask({ id: 14, run: null, about: { type: 'unlock', name: 'Khóa' } });
  await screen.findByLabelText('Mật khẩu của két');
  await act(async () => vault.emit({ type: 'askClosed', id: 14 }));
  await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());

  act(() => void askToUnlock());
  await screen.findByLabelText('Mật khẩu của két');
  await ask({ id: 15, run: null, about: { type: 'unlock', name: 'Khóa' } });
  await act(async () => vault.emit({ type: 'askClosed', id: 15 }));
  expect(screen.getByLabelText('Mật khẩu của két')).toBeVisible();
  await dismiss();
  expect(answers()).toEqual([]);
});

it('không mở khóa thì mọi request đang đợi đều được trả lời', async () => {
  start([vaultItem('Khóa')], { password: true, locked: true });
  await ask({ id: 9, run: null, about: { type: 'unlock', name: 'Khóa' } });
  await ask({ id: 10, run: null, about: { type: 'unlock', name: 'Token' } });
  await screen.findByLabelText('Mật khẩu của két');
  await userEvent.keyboard('{Escape}');
  await waitFor(() =>
    expect(answers()).toEqual([
      { id: 9, answer: 'deny' },
      { id: 10, answer: 'deny' },
    ]),
  );
});

it('câu của một lần chạy thì cất đi được mà chưa trả lời, mở lại vẫn còn', async () => {
  start([vaultItem('Khóa')], { password: true, locked: true });
  const waiting: Ask = { id: 20, run: 7, about: { type: 'unlock', name: 'Khóa' } };
  await ask(waiting);
  await userEvent.click(await screen.findByRole('button', { name: 'Để sau' }));
  await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
  expect(answers()).toEqual([]);
  expect(useAsks.getState().list.map(({ id }) => id)).toContain(20);

  act(() => showAsks([waiting]));
  await userEvent.type(await screen.findByLabelText('Mật khẩu của két'), `${PASSWORD}{Enter}`);
  await waitFor(() => expect(answers()).toEqual([{ id: 20, answer: 'once' }]));
});

it('lần gửi lẻ cũng đợi két cùng lần chạy thì hộp không cất đi được nữa', async () => {
  start([vaultItem('Khóa')], { password: true, locked: true });
  await ask({ id: 22, run: 7, about: { type: 'unlock', name: 'Khóa' } });
  await screen.findByRole('button', { name: 'Để sau' });
  await ask({ id: 23, run: null, about: { type: 'unlock', name: 'Khóa' } });
  expect(screen.queryByRole('button', { name: 'Để sau' })).toBeNull();
  await dismiss();
  await waitFor(() => expect(answers()).toHaveLength(2));
});

it('đang chạy cả collection thì phím Escape chỉ cất câu hỏi đi', async () => {
  start([vaultItem('Khóa')], { password: true, locked: true });
  await ask({ id: 24, run: 7, about: { type: 'unlock', name: 'Khóa' } });
  await screen.findByLabelText('Mật khẩu của két');
  await dismiss();
  await ask({ ...script(25), run: 7 });
  await question();
  await dismiss();
  expect(answers()).toEqual([]);
});

it('câu của một lần gửi không có nút cất đi, vì không có chỗ mở lại', async () => {
  start([vaultItem('Khóa')]);
  await ask(script(21));
  await question();
  expect(screen.queryByRole('button', { name: 'Để sau' })).toBeNull();
  await dismiss();
});
