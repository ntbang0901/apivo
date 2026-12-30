import { render, screen, within } from '@testing-library/react';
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
    'remote.workspaces': () => [],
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
});
