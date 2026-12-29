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
const question = () => screen.findByRole('dialog', { name: 'Let a script use the vault?' });

function start(...args: Parameters<typeof fakeVault>) {
  vault = fakeVault(...args);
  fillWorld();
  render(<DialogHost />);
}

it('says which script wants which item, and an accidental Enter refuses', async () => {
  start([vaultItem('Khóa')]);
  await ask(script(1));
  expect(await question()).toHaveTextContent('read “Khóa”');
  expect(await question()).toHaveTextContent('Tạo đơn, before the request');
  await waitFor(() => expect(screen.getByRole('button', { name: 'Deny' })).toHaveFocus());
  await userEvent.keyboard('{Enter}');
  await waitFor(() => expect(answers()).toEqual([{ id: 1, answer: 'deny' }]));
});

it('closing the dialog also refuses', async () => {
  start([vaultItem('Khóa')]);
  await ask(script(2));
  await question();
  await userEvent.keyboard('{Escape}');
  await waitFor(() => expect(answers()).toEqual([{ id: 2, answer: 'deny' }]));
});

it('several questions are asked one by one, each once', async () => {
  start([vaultItem('Khóa')]);
  await ask(script(3));
  await ask(script(3));
  await ask(script(4, { names: ['Token'], action: 'write' }));
  expect(await question()).toHaveTextContent('read “Khóa”');
  await userEvent.click(screen.getByRole('button', { name: 'Allow this time' }));
  await waitFor(async () => expect(await question()).toHaveTextContent('write to “Token”'));
  await userEvent.click(screen.getByRole('button', { name: 'Always allow for this collection' }));
  await waitFor(() =>
    expect(answers()).toEqual([
      { id: 3, answer: 'once' },
      { id: 4, answer: 'always' },
    ]),
  );
});

it('an abandoned send puts the question away without answering for it', async () => {
  start([vaultItem('Khóa')]);
  await ask(script(5));
  await question();
  await act(async () => vault.emit({ type: 'askClosed', id: 5 }));
  await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
  expect(answers()).toEqual([]);
});

it('the script can be read right inside the question', async () => {
  start([vaultItem('Khóa')]);
  await ask(script(11));
  expect(await question()).not.toHaveTextContent('pm.vault.get');
  await userEvent.click(screen.getByText('Show script'));
  expect(await screen.findByRole('textbox', { name: 'Script' })).toHaveTextContent(
    "pm.vault.get('Khóa')",
  );
  await dismiss();
});

it('a new script, or one edited outside the app, is said and opened', async () => {
  start([vaultItem('Khóa')]);
  await ask(script(6, { changed: true }));
  expect(await question()).toHaveTextContent('new or was changed outside the app');
  expect(await screen.findByRole('textbox', { name: 'Script' })).toHaveTextContent('pm.vault.get');
  await dismiss();
});

it('several requests waiting on the vault ask the password once', async () => {
  start([vaultItem('Khóa')], { password: true, locked: true });
  await ask({ id: 7, run: null, about: { type: 'unlock', name: 'Khóa' } });
  await ask({ id: 8, run: null, about: { type: 'unlock', name: 'Khóa' } });
  await userEvent.type(await screen.findByLabelText('Vault password'), `${PASSWORD}{Enter}`);
  await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
  expect(vault.paramsOf('vault.unlock')).toHaveLength(1);
  await waitFor(() =>
    expect(answers()).toEqual([
      { id: 7, answer: 'once' },
      { id: 8, answer: 'once' },
    ]),
  );
});

it('a question arriving before the lock news still asks the password', async () => {
  start([vaultItem('Khóa')], { password: true, locked: true });
  act(() => useVault.setState({ state: { ...OPEN, password: true } }));
  await ask({ id: 12, run: null, about: { type: 'unlock', name: 'Khóa' } });
  await userEvent.type(await screen.findByLabelText('Vault password'), `${PASSWORD}{Enter}`);
  await waitFor(() => expect(answers()).toEqual([{ id: 12, answer: 'once' }]));
});

it('the vault unlocking as the question arrives still lets the request continue', async () => {
  start([vaultItem('Khóa')], { password: true, locked: false });
  await ask({ id: 13, run: null, about: { type: 'unlock', name: 'Khóa' } });
  await waitFor(() => expect(answers()).toEqual([{ id: 13, answer: 'once' }]));
  expect(screen.queryByRole('dialog')).toBeNull();
});

it('cancelling the send removes its unlock dialog, while one the user opened stays', async () => {
  start([vaultItem('Khóa')], { password: true, locked: true });
  await ask({ id: 14, run: null, about: { type: 'unlock', name: 'Khóa' } });
  await screen.findByLabelText('Vault password');
  await act(async () => vault.emit({ type: 'askClosed', id: 14 }));
  await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());

  act(() => void askToUnlock());
  await screen.findByLabelText('Vault password');
  await ask({ id: 15, run: null, about: { type: 'unlock', name: 'Khóa' } });
  await act(async () => vault.emit({ type: 'askClosed', id: 15 }));
  expect(screen.getByLabelText('Vault password')).toBeVisible();
  await dismiss();
  expect(answers()).toEqual([]);
});

it('not unlocking answers every waiting request', async () => {
  start([vaultItem('Khóa')], { password: true, locked: true });
  await ask({ id: 9, run: null, about: { type: 'unlock', name: 'Khóa' } });
  await ask({ id: 10, run: null, about: { type: 'unlock', name: 'Token' } });
  await screen.findByLabelText('Vault password');
  await userEvent.keyboard('{Escape}');
  await waitFor(() =>
    expect(answers()).toEqual([
      { id: 9, answer: 'deny' },
      { id: 10, answer: 'deny' },
    ]),
  );
});

it("a run's question can be set aside unanswered and is still there when reopened", async () => {
  start([vaultItem('Khóa')], { password: true, locked: true });
  const waiting: Ask = { id: 20, run: 7, about: { type: 'unlock', name: 'Khóa' } };
  await ask(waiting);
  await userEvent.click(await screen.findByRole('button', { name: 'Later' }));
  await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
  expect(answers()).toEqual([]);
  expect(useAsks.getState().list.map(({ id }) => id)).toContain(20);

  act(() => showAsks([waiting]));
  await userEvent.type(await screen.findByLabelText('Vault password'), `${PASSWORD}{Enter}`);
  await waitFor(() => expect(answers()).toEqual([{ id: 20, answer: 'once' }]));
});

it('once a single send waits on the vault with a run, the dialog can no longer be set aside', async () => {
  start([vaultItem('Khóa')], { password: true, locked: true });
  await ask({ id: 22, run: 7, about: { type: 'unlock', name: 'Khóa' } });
  await screen.findByRole('button', { name: 'Later' });
  await ask({ id: 23, run: null, about: { type: 'unlock', name: 'Khóa' } });
  expect(screen.queryByRole('button', { name: 'Later' })).toBeNull();
  await dismiss();
  await waitFor(() => expect(answers()).toHaveLength(2));
});

it('while running a whole collection Escape only sets the question aside', async () => {
  start([vaultItem('Khóa')], { password: true, locked: true });
  await ask({ id: 24, run: 7, about: { type: 'unlock', name: 'Khóa' } });
  await screen.findByLabelText('Vault password');
  await dismiss();
  await ask({ ...script(25), run: 7 });
  await question();
  await dismiss();
  expect(answers()).toEqual([]);
});

it("a single send's question has no set-aside button, since there is nowhere to reopen it", async () => {
  start([vaultItem('Khóa')]);
  await ask(script(21));
  await question();
  expect(screen.queryByRole('button', { name: 'Later' })).toBeNull();
  await dismiss();
});
