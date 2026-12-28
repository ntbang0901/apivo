import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, it, vi } from 'vitest';
import { platform } from '@/platform';
import { DialogHost } from '@/ui/dialogs';
import { ToastHost } from '@/ui/toast';
import { fakeVault, vaultItem } from '../../../tests/vault';
import { fillWorld } from '../../../tests/world';
import { exportVault } from './ExportDialog';
import { importVault } from './ImportDialog';
import { changePassword } from './password';
import { resetVault } from './reset';

function start(...args: Parameters<typeof fakeVault>) {
  const vault = fakeVault(...args);
  fillWorld();
  render(
    <>
      <DialogHost />
      <ToastHost />
    </>,
  );
  return vault;
}
const type = async (label: string | RegExp, text: string) =>
  userEvent.type(await screen.findByLabelText(label), text);

it('xuất không mã hóa thì phải gõ xác nhận, gõ thiếu dấu cũng tính', async () => {
  vi.spyOn(platform, 'pickSavePath').mockResolvedValue('/nha/ket.json');
  const vault = start([vaultItem('Khóa')], {}, { 'vault.export': () => ({ linked: 0, count: 1 }) });
  void exportVault();
  await userEvent.click(await screen.findByRole('radio', { name: 'Not encrypted' }));
  const go = screen.getByRole('button', { name: 'Choose where to save…' });
  expect(go).toBeDisabled();
  await type(/^Gõ “không mã hóa”/, 'khong ma hoa');
  await userEvent.click(go);
  expect(await screen.findByText(/This file contains the real values/)).toBeVisible();
  expect(vault.paramsOf('vault.export')).toEqual([{ path: '/nha/ket.json', plain: true }]);
});

it('hai lần gõ mật khẩu của file khác nhau thì chưa cho xuất', async () => {
  start([vaultItem('Khóa')]);
  void exportVault();
  await type('Mật khẩu của file', 'mot-hai-ba');
  await type('Gõ lại mật khẩu', 'mot-hai');
  expect(screen.getByText("The two don't match")).toBeVisible();
  expect(screen.getByRole('button', { name: 'Choose where to save…' })).toBeDisabled();
  await userEvent.keyboard('{Escape}');
});

it('nhập file có mã hóa: hỏi mật khẩu, xem trước, rồi giữ bản trong két', async () => {
  vi.spyOn(platform, 'pickFiles').mockResolvedValue(['/nha/ket.json']);
  const item = (name: string, taken: boolean) => ({ name, hasValue: true, domains: [], taken });
  const items = [item('Khóa', true), item('Token', false)];
  const vault = start(
    [vaultItem('Khóa')],
    {},
    {
      'vault.readImport': ({ password }) => {
        if (!password) return { needsPassword: true, items: [], skipped: [] };
        return { needsPassword: false, items, skipped: [{ name: 'Lạ', reason: 'thiếu tên' }] };
      },
      'vault.import': () => ({ added: 1, replaced: 0, kept: 1 }),
    },
  );
  void importVault();
  await type('Mật khẩu của file', 'mk{Enter}');
  expect(await screen.findByText('Lạ: Thiếu tên')).toBeVisible();
  await userEvent.click(screen.getByRole('button', { name: 'Import 1 item' }));
  expect(await screen.findByText('Imported 1 item into the vault')).toBeVisible();
  expect(vault.paramsOf('vault.import')).toEqual([
    { path: '/nha/ket.json', password: 'mk', onTaken: 'keep' },
  ]);
});

it('đóng hộp mã khôi phục khi chưa cất thì nhắc và cho tạo mã khác', async () => {
  start([], {}, { 'vault.setPassword': () => ({ code: 'AAAA-BBBB' }) });
  void changePassword();
  await type('Mật khẩu mới', 'mat khau dai');
  await type('Gõ lại mật khẩu mới', 'mat khau dai{Enter}');
  expect(await screen.findByText('AAAA-BBBB')).toBeVisible();
  expect(screen.getByRole('button', { name: 'Done' })).toBeDisabled();
  await userEvent.keyboard('{Escape}');
  expect(await screen.findByText("You haven't stored the recovery code")).toBeVisible();
  expect(screen.queryByText('AAAA-BBBB')).toBeNull();
});

it('đặt lại két chỉ chạy sau khi gõ đúng câu xác nhận', async () => {
  const vault = start([vaultItem('Khóa')]);
  void resetVault();
  const go = await screen.findByRole('button', { name: 'Delete all values' });
  await type(/^Gõ “đặt lại két”/, 'dat lai');
  expect(go).toBeDisabled();
  await type(/^Gõ “đặt lại két”/, ' ket');
  expect(vault.paramsOf('vault.reset')).toEqual([]);
  await userEvent.click(go);
  await waitFor(() => expect(vault.paramsOf('vault.reset')).toHaveLength(1));
});
