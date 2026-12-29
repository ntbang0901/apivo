import { act, render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { platform } from '@/platform';
import { useTabs } from '@/state/tabs';
import { setVaultPrompts } from '@/state/vault';
import { useVaultSearch } from '@/state/vaultPage';
import { DialogHost } from '@/ui/dialogs';
import { ToastHost } from '@/ui/toast';
import { fakeVault, PASSWORD, vaultItem } from '../../../tests/vault';
import { fillWorld } from '../../../tests/world';
import { SEEN_FOR } from '../parts/vaultValue';
import { addItem } from './ItemDialog';
import { askToUnlock } from './unlock';
import { VaultTab } from './VaultTab';

function open(...args: Parameters<typeof fakeVault>) {
  const vault = fakeVault(...args);
  fillWorld();
  render(
    <>
      <VaultTab />
      <DialogHost />
      <ToastHost />
    </>,
  );
  return vault;
}

const press = (name: string | RegExp) => userEvent.click(screen.getByRole('button', { name }));
const row = (name: string) => screen.getByRole('row', { name: new RegExp(name) });

beforeEach(() => {
  useVaultSearch.setState({ query: '' });
  setVaultPrompts({ unlock: async () => (await askToUnlock()) === true, add: addItem });
});
afterEach(() => {
  vi.useRealTimers();
  useTabs.setState({ active: null });
});

describe('the vault page', () => {
  it('coming back to the app shows the item just added in the terminal', async () => {
    let list = [vaultItem('Khóa')];
    open(list, {}, { 'vault.list': () => list });
    list = [...list, vaultItem('Từ terminal')];
    act(() => void window.dispatchEvent(new Event('focus')));
    expect(await screen.findByRole('row', { name: /Từ terminal/ })).toBeVisible();
  });

  it('a hidden tab does not reread the whole workspace on every file change', async () => {
    const vault = open([vaultItem('Khóa')], {}, { 'workspace.nodes': () => [] });
    const change = () =>
      act(async () =>
        vault.emit({ type: 'itemsChanged', added: [], changed: [], removed: [], moved: false }),
      );
    await change();
    expect(vault.paramsOf('vault.uses')).toEqual([]);
    act(() => useTabs.setState({ active: { type: 'vault', id: 'vault' } }));
    await waitFor(() => expect(vault.paramsOf('vault.uses')).toHaveLength(1));
    await change();
    await waitFor(() => expect(vault.paramsOf('vault.uses')).toHaveLength(2));
  });

  it('a too short value says up front it cannot be masked', async () => {
    open([]);
    void addItem();
    const value = await screen.findByLabelText('Value');
    await userEvent.type(value, 'abc');
    expect(screen.getByText(/Shorter than 4|shorter than 4/)).toBeVisible();
    await userEvent.type(value, 'd');
    expect(screen.queryByText(/Shorter than 4|shorter than 4/)).toBeNull();
    await userEvent.keyboard('{Escape}');
  });

  it('values are always masked, shown on press, then masked again', async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    open([vaultItem('Khóa')]);
    expect(row('Khóa')).not.toHaveTextContent('gia-tri');
    await press('Show the value of Khóa');
    expect(await screen.findByText('gia-tri-cua-Khóa')).toBeVisible();
    act(() => vi.advanceTimersByTime(SEEN_FOR));
    expect(screen.queryByText('gia-tri-cua-Khóa')).toBeNull();
  });

  it('copy a value without showing it', async () => {
    const copy = vi.spyOn(platform, 'copy').mockResolvedValue();
    open([vaultItem('Khóa')]);
    await press('Copy the value of Khóa');
    expect(await screen.findByText('Copied the value of “Khóa”')).toBeVisible();
    expect(copy).toHaveBeenCalledWith('gia-tri-cua-Khóa');
    expect(screen.queryByText('gia-tri-cua-Khóa')).toBeNull();
  });

  it('a locked vault asks the password, then finishes what was pressed', async () => {
    open([vaultItem('Khóa')], { password: true, locked: true });
    await press('Show the value of Khóa');
    const field = await screen.findByLabelText('Vault password');
    await userEvent.type(field, 'sai{Enter}');
    expect(await screen.findByText('Mật khẩu chưa đúng')).toBeVisible();
    await userEvent.clear(field);
    await userEvent.type(field, `${PASSWORD}{Enter}`);
    expect(await screen.findByText('gia-tri-cua-Khóa')).toBeVisible();
    await waitFor(() => expect(screen.queryByText('The vault is locked')).toBeNull());
    expect(screen.getByText('gia-tri-cua-Khóa')).toBeVisible();
  });

  it('not unlocking is fine, with no error', async () => {
    open([vaultItem('Khóa')], { password: true, locked: true });
    await press('Show the value of Khóa');
    await screen.findByLabelText('Vault password');
    await userEvent.keyboard('{Escape}');
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    expect(screen.queryByText(/Could not read it/)).toBeNull();
  });

  it('deletes only selected items still visible on screen, with undo', async () => {
    const vault = open([vaultItem('Khóa A'), vaultItem('Khóa B'), vaultItem('Token')]);
    await userEvent.click(screen.getByRole('checkbox', { name: 'Select all' }));
    await userEvent.type(screen.getByRole('searchbox', { name: 'Search the vault' }), 'khoa');
    expect(await screen.findByText('2 selected')).toBeVisible();
    await press('Delete');
    await waitFor(() => expect(vault.names()).toEqual(['Token']));
    await press('Undo');
    await waitFor(() => expect(vault.names()).toEqual(['Khóa A', 'Khóa B', 'Token']));
  });

  it('filters items with no value and disabled ones', async () => {
    open([
      vaultItem('Đủ'),
      vaultItem('Trống', { hasValue: false }),
      vaultItem('Tắt', { enabled: false }),
    ]);
    const names = () =>
      screen.getAllByRole('row').flatMap((line) => line.getAttribute('data-row') ?? []);
    await userEvent.click(screen.getByRole('radio', { name: 'No value yet' }));
    expect(names()).toEqual(['Trống']);
    await userEvent.click(screen.getByRole('radio', { name: 'Off' }));
    expect(names()).toEqual(['Tắt']);
  });

  it('an empty vault explains how to use it and invites adding', async () => {
    const vault = open([]);
    expect(screen.getByText(/{{vault:name}}/)).toBeVisible();
    await press('Add to the vault');
    await userEvent.type(await screen.findByLabelText('Name'), 'Khóa mới');
    await userEvent.type(screen.getByLabelText('Value'), 'mot-bi-mat{Enter}');
    expect(await screen.findByText('Added “Khóa mới” to the vault')).toBeVisible();
    expect(vault.paramsOf('vault.add')).toEqual([
      { name: 'Khóa mới', note: '', domains: [], value: 'mot-bi-mat' },
    ]);
  });
});

describe('editing an item', () => {
  it('without touching the value none is sent', async () => {
    const vault = open([vaultItem('Khóa', { domains: ['a.vn'] })]);
    await press('Khóa');
    const dialog = await screen.findByRole('dialog', { name: 'Edit “Khóa”' });
    await userEvent.type(within(dialog).getByLabelText('Only sent to'), '{Enter}*.b.vn');
    await userEvent.click(within(dialog).getByRole('button', { name: 'Save' }));
    await waitFor(() => expect(dialog).not.toBeInTheDocument());
    expect(vault.paramsOf('vault.change')).toEqual([
      { id: 'id Khóa', name: 'Khóa', note: '', domains: ['a.vn', '*.b.vn'] },
    ]);
    expect(vault.paramsOf('vault.setValue')).toEqual([]);
  });

  it('replacing the value applies the host list first', async () => {
    const vault = open([vaultItem('Khóa')]);
    await press('Khóa');
    await userEvent.type(await screen.findByLabelText('Value'), 'moi{Enter}');
    await waitFor(() =>
      expect(vault.paramsOf('vault.setValue')).toEqual([{ id: 'id Khóa', value: 'moi' }]),
    );
    const order = vault.calls.map(({ method }) => method);
    expect(order.indexOf('vault.change')).toBeLessThan(order.indexOf('vault.setValue'));
  });

  it('a duplicate name is said at the field and cannot be saved', async () => {
    open([vaultItem('Khóa'), vaultItem('Token')]);
    await press('Khóa');
    const name = await screen.findByLabelText('Name');
    await userEvent.clear(name);
    await userEvent.type(name, 'Token');
    expect(screen.getByText('The vault already has an item with this name')).toBeVisible();
    expect(screen.getByRole('button', { name: 'Save' })).toBeDisabled();
  });
});
