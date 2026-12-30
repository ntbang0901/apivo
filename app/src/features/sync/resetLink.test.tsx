import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, it } from 'vitest';
import type { Peeked, ServerView } from '@/engine/api';
import { DialogHost } from '@/ui/dialogs';
import { fakeEngine } from '../../../tests/engine';
import { fillWorld } from '../../../tests/world';
import { openReset, serverOfReset } from './resetLink';

const link = `https://team.test:8443/apivo/reset?code=s1p_${'a'.repeat(43)}`;
const known: ServerView = {
  id: 's',
  name: 'team.test',
  address: 'https://team.test:8443/apivo/',
  pin: 'ab',
  account: null,
  workspaces: [],
};
const strange: Peeked = {
  server: 'x',
  address: 'https://team.test:8443/apivo',
  pin: 'cd',
  unconfirmed: true,
  known: null,
  moved: null,
  browser: false,
};

it('is told from other addresses, wrapped in angle brackets or not', () => {
  expect(serverOfReset(` <${link}> `)).toBe('https://team.test:8443/apivo');
  for (const other of [
    link.replace('https', 'http'),
    link.slice(0, -1),
    'https://team.test/reset',
    `${link}&next=https://elsewhere.test`,
  ]) {
    expect(serverOfReset(other), other).toBeNull();
  }
});

it('goes over the pinned connection of a server this machine knows', async () => {
  const engine = fakeEngine({ 'remote.list': () => [known], 'remote.resetPassword': () => null });
  fillWorld([]);
  render(<DialogHost />);
  await openReset(`<${link}>`);
  const chosen = 'a long passphrase of mine';
  await userEvent.type(await screen.findByLabelText('New password'), chosen);
  await userEvent.type(screen.getByLabelText('New password again'), chosen);
  await userEvent.click(screen.getByRole('button', { name: 'Change password' }));
  await waitFor(() =>
    expect(engine.paramsOf('remote.resetPassword')).toEqual([
      { server: 's', address: known.address, pin: 'ab', link, password: chosen },
    ]),
  );
  expect(engine.paramsOf('remote.peek')).toEqual([]);
});

it('never sends a password to a certificate nobody has compared', async () => {
  fakeEngine({ 'remote.list': () => [], 'remote.peek': () => strange });
  fillWorld([]);
  render(<DialogHost />);
  await openReset(link);
  expect(await screen.findByLabelText('Invite link or server URL')).toHaveValue(
    'https://team.test:8443/apivo',
  );
  expect(screen.queryByLabelText('New password')).not.toBeInTheDocument();
});
