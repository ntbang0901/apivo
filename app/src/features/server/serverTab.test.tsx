import { render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it } from 'vitest';
import type { KeyInfo, ServerView } from '@/engine/api';
import { DialogHost } from '@/ui/dialogs';
import { fakeEngine } from '../../../tests/engine';
import { fillWorld } from '../../../tests/world';
import { ServerTab } from './ServerTab';

const server: ServerView = {
  id: 's',
  name: 'team.test',
  address: 'https://team.test/',
  pin: null,
  account: { id: 'a', login: 'linh', name: 'Linh' },
  workspaces: [],
};

const key: KeyInfo = {
  id: 'k',
  name: 'pipeline',
  hint: 'wxyz',
  account: 'a',
  accountName: 'Linh',
  service: false,
  limits: {},
  createdAt: 0,
  expiresAt: null,
  usedAt: null,
  usedIp: null,
  off: false,
  revokedAt: null,
};

function open() {
  const engine = fakeEngine({
    'remote.list': () => [server],
    'remote.account': () => ({
      login: 'linh',
      name: 'Linh',
      role: 'developer',
      manages: false,
      twoFactor: false,
      recoveryLeft: 0,
      email: null,
      sendsMail: false,
    }),
    'remote.keys': () => [key],
    'remote.workspaces': () => [
      { id: 'w', name: 'Payments', items: 0, canEdit: true, canShare: false, here: false },
    ],
    'remote.collections': () => [{ id: 'c', name: 'Checkout API' }],
    'remote.keyPolicy': () => ({ maxDays: null }),
    'remote.newKey': () => ({ key, token: 's1k_made_in_a_test' }),
    'remote.changeKey': () => key,
  });
  fillWorld([]);
  render(
    <>
      <DialogHost />
      <ServerTab tab={{ id: 's', kind: 'server' } as never} />
    </>,
  );
  return engine;
}

describe('the server tab of someone who only develops', () => {
  it('shows their own account, devices and keys and nothing else', async () => {
    open();
    const nav = await screen.findByRole('navigation', { name: 'Server sections' });
    const offered = within(nav)
      .getAllByRole('button')
      .map((button) => button.textContent);
    expect(offered).toEqual(['My account', 'Devices', 'API keys']);
  });

  it('renames a key from its row', async () => {
    const engine = open();
    const nav = await screen.findByRole('navigation', { name: 'Server sections' });
    await userEvent.click(within(nav).getByRole('button', { name: 'API keys' }));
    await userEvent.click(await screen.findByRole('button', { name: 'Actions for pipeline' }));
    await userEvent.click(await screen.findByRole('menuitem', { name: 'Rename…' }));
    const box = await screen.findByRole('dialog', { name: 'Rename the key “pipeline”' });
    const field = within(box).getByRole('textbox');
    await userEvent.clear(field);
    await userEvent.type(field, 'nightly');
    await userEvent.click(within(box).getByRole('button', { name: 'Rename' }));
    expect(engine.paramsOf('remote.changeKey')).toEqual([
      { server: 's', key: 'k', name: 'nightly' },
    ]);
  });

  // Last: the dialog showing the new key stays open.
  it('narrows a new key to a collection of a workspace that is not open', async () => {
    const engine = open();
    const nav = await screen.findByRole('navigation', { name: 'Server sections' });
    await userEvent.click(within(nav).getByRole('button', { name: 'API keys' }));
    await userEvent.click(await screen.findByRole('button', { name: 'New key…' }));
    const form = await screen.findByRole('dialog', { name: 'New API key' });
    await userEvent.type(within(form).getByLabelText('Key name'), 'ci');
    await userEvent.click(within(form).getByRole('combobox', { name: 'Where it works' }));
    await userEvent.click(await screen.findByRole('option', { name: 'Payments' }));
    await userEvent.click(await within(form).findByRole('combobox', { name: 'Collection' }));
    await userEvent.click(await screen.findByRole('option', { name: 'Checkout API' }));
    await userEvent.click(within(form).getByRole('button', { name: 'Create key' }));
    await waitFor(() =>
      expect(engine.paramsOf('remote.newKey')).toEqual([
        {
          server: 's',
          name: 'ci',
          days: 90,
          limits: { acts: 'read', workspace: 'w', root: 'c' },
        },
      ]),
    );
  });
});
