import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, expect, test } from 'vitest';
import { blankRequest } from '@/state/blank';
import { setVaultPrompts } from '@/state/vault';
import { useVaultSearch } from '@/state/vaultPage';
import { DialogHost } from '@/ui/dialogs';
import { type FakeEngine, fakeEngine } from '../../../tests/engine';
import { sendReport } from '../../../tests/report';
import { fakeVault, vaultItem } from '../../../tests/vault';
import { fillWorld } from '../../../tests/world';
import { Warnings } from './Warnings';

let engine: FakeEngine;
beforeEach(() => {
  engine = fakeEngine();
  fillWorld([{ id: 'a', open: true, doc: { kind: 'request', ...blankRequest() } }]);
});

function show(...names: string[]) {
  const warnings = [`biến chưa khai báo: ${names.join(', ')}`];
  const report = sendReport({ warnings, missingVariables: names });
  render(
    <>
      <Warnings id="a" report={report} />
      <DialogHost />
    </>,
  );
}

test('a missing variable can be declared right from the warning', async () => {
  show('địa_chỉ');
  await userEvent.click(screen.getByRole('button', { name: 'Set địa_chỉ' }));
  await userEvent.type(await screen.findByLabelText('Value in globals'), 'a.vn');
  await userEvent.keyboard('{Enter}');

  await expect
    .poll(() => engine.paramsOf('variables.keep'))
    .toEqual([{ scope: 'globals', name: 'địa_chỉ', value: 'a.vn', secret: false }]);
});

test('a variable named like a secret is kept secret by default, and what is typed is masked', async () => {
  show('api_key');
  await userEvent.click(screen.getByRole('button', { name: 'Set api_key' }));
  const field = await screen.findByLabelText('Value in globals');
  expect(field).toHaveAttribute('type', 'password');
  await userEvent.type(field, 'k-1{Enter}');
  await expect
    .poll(() => engine.paramsOf('variables.keep'))
    .toEqual([{ scope: 'globals', name: 'api_key', value: 'k-1', secret: true }]);
});

test('with dozens of missing variables the warning stays compact', async () => {
  show(...Array.from({ length: 60 }, (_, index) => `bien_${index}`));
  expect(screen.getAllByRole('button', { name: /^Set/ })).toHaveLength(3);
  expect(screen.queryByText(/bien_59/)).toBeNull();
  await userEvent.click(screen.getByRole('button', { name: /Show all/ }));
  expect(screen.getByText(/bien_59/)).toBeVisible();
});

test('a missing vault item can be filled at once, and an empty existing one opens the vault page', async () => {
  const vault = fakeVault([vaultItem('Trống', { hasValue: false })]);
  setVaultPrompts({ unlock: async () => false, add: async ({ name = '' }) => name });
  show('vault:Khóa', 'vault:Trống');
  await userEvent.click(screen.getByRole('button', { name: 'Fill in “Khóa” in the vault' }));
  await expect.poll(() => vault.paramsOf('vault.list').length).toBeGreaterThan(0);
  await userEvent.click(screen.getByRole('button', { name: 'Fill in “Trống” in the vault' }));
  await expect.poll(() => useVaultSearch.getState().query).toBe('Trống');
});
