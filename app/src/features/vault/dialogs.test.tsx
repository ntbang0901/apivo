import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, it, onTestFinished, vi } from 'vitest';
import { addVietnamese, setLanguage } from '@/i18n';
import { platform } from '@/platform';
import { DialogHost } from '@/ui/dialogs';
import { ToastHost } from '@/ui/toast';
import { fakeVault, vaultItem } from '../../../tests/vault';
import { fillWorld } from '../../../tests/world';
import { vietnamese as parts } from '../parts/vietnamese';
import { exportVault } from './ExportDialog';
import { importVault } from './ImportDialog';
import { changePassword } from './password';
import { resetVault } from './reset';
import { vietnamese } from './vietnamese';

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

it('exporting unencrypted requires typing the confirmation, checked even without accents', async () => {
  vi.spyOn(platform, 'pickSavePath').mockResolvedValue('/nha/ket.json');
  const vault = start([vaultItem('Khóa')], {}, { 'vault.export': () => ({ linked: 0, count: 1 }) });
  // The phrase to type carries diacritics only in Vietnamese.
  addVietnamese({ ...parts, ...vietnamese });
  setLanguage('vi');
  onTestFinished(() => setLanguage('en'));
  void exportVault();
  await userEvent.click(await screen.findByRole('radio', { name: 'Không mã hóa' }));
  const go = screen.getByRole('button', { name: 'Chọn nơi lưu…' });
  expect(go).toBeDisabled();
  await type(/^Gõ “không mã hóa”/, 'khong ma hoa');
  await userEvent.click(go);
  expect(await screen.findByText(/File này chứa giá trị thật/)).toBeVisible();
  expect(vault.paramsOf('vault.export')).toEqual([{ path: '/nha/ket.json', plain: true }]);
});

it('two different entries of the file password block export', async () => {
  start([vaultItem('Khóa')]);
  void exportVault();
  await type('File password', 'mot-hai-ba');
  await type('Type the password again', 'mot-hai');
  expect(screen.getByText("The two don't match")).toBeVisible();
  expect(screen.getByRole('button', { name: 'Choose where to save…' })).toBeDisabled();
  await userEvent.keyboard('{Escape}');
});

it("importing an encrypted file asks the password, previews, then keeps the vault's copy", async () => {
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
  await type('File password', 'mk{Enter}');
  expect(await screen.findByText('Lạ: Thiếu tên')).toBeVisible();
  await userEvent.click(screen.getByRole('button', { name: 'Import 1 item' }));
  expect(await screen.findByText('Imported 1 item into the vault')).toBeVisible();
  expect(vault.paramsOf('vault.import')).toEqual([
    { path: '/nha/ket.json', password: 'mk', onTaken: 'keep' },
  ]);
});

it('closing the recovery code before saving it warns and offers a new one', async () => {
  start([], {}, { 'vault.setPassword': () => ({ code: 'AAAA-BBBB' }) });
  void changePassword();
  await type('New password', 'mat khau dai');
  await type('Type the new password again', 'mat khau dai{Enter}');
  expect(await screen.findByText('AAAA-BBBB')).toBeVisible();
  expect(screen.getByRole('button', { name: 'Done' })).toBeDisabled();
  await userEvent.keyboard('{Escape}');
  expect(await screen.findByText("You haven't stored the recovery code")).toBeVisible();
  expect(screen.queryByText('AAAA-BBBB')).toBeNull();
});

it('resetting the vault only runs after typing the exact phrase', async () => {
  const vault = start([vaultItem('Khóa')]);
  void resetVault();
  const go = await screen.findByRole('button', { name: 'Delete all values' });
  await type(/^Type “reset vault”/, 'reset');
  expect(go).toBeDisabled();
  await type(/^Type “reset vault”/, ' vault');
  expect(vault.paramsOf('vault.reset')).toEqual([]);
  await userEvent.click(go);
  await waitFor(() => expect(vault.paramsOf('vault.reset')).toHaveLength(1));
});
