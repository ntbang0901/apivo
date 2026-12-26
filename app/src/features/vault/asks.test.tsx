import { act, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, it } from 'vitest';
import type { VaultAsk } from '@/engine/api';
import { DialogHost } from '@/ui/dialogs';
import { type FakeVault, fakeVault, PASSWORD, vaultItem } from '../../../tests/vault';
import { fillWorld } from '../../../tests/world';
import { listenForAsks } from './asks';

listenForAsks();
let vault: FakeVault;

const script = (id: number, change: object = {}): VaultAsk => ({
  id,
  about: {
    type: 'script',
    owner: 'Thanh toán',
    single: false,
    place: 'Tạo đơn',
    placeId: 'a',
    phase: 'beforeRequest',
    request: 'Tạo đơn',
    action: 'read',
    names: ['Khóa'],
    changed: false,
    ...change,
  },
});
const ask = (ask: VaultAsk) => act(async () => vault.emit({ type: 'vaultAsked', ask }));
const answers = () => vault.paramsOf('vault.answer');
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
  await act(async () => vault.emit({ type: 'vaultAskClosed', id: 5 }));
  await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
  expect(answers()).toEqual([]);
});

it('script vừa bị sửa ở ngoài app thì nói ra', async () => {
  start([vaultItem('Khóa')]);
  await ask(script(6, { changed: true }));
  expect(await question()).toHaveTextContent('nội dung vừa đổi ở ngoài app');
  await userEvent.keyboard('{Escape}');
});

it('nhiều request cùng đợi két thì chỉ hỏi mật khẩu một lần', async () => {
  start([vaultItem('Khóa')], { password: true, locked: true });
  await ask({ id: 7, about: { type: 'unlock', name: 'Khóa' } });
  await ask({ id: 8, about: { type: 'unlock', name: 'Khóa' } });
  await userEvent.type(await screen.findByLabelText('Mật khẩu của két'), `${PASSWORD}{Enter}`);
  await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
  expect(vault.paramsOf('vault.unlock')).toHaveLength(1);
  expect(answers()).toEqual([]);
});

it('không mở khóa thì mọi request đang đợi đều được trả lời', async () => {
  start([vaultItem('Khóa')], { password: true, locked: true });
  await ask({ id: 9, about: { type: 'unlock', name: 'Khóa' } });
  await ask({ id: 10, about: { type: 'unlock', name: 'Token' } });
  await screen.findByLabelText('Mật khẩu của két');
  await userEvent.keyboard('{Escape}');
  await waitFor(() =>
    expect(answers()).toEqual([
      { id: 9, answer: 'deny' },
      { id: 10, answer: 'deny' },
    ]),
  );
});
