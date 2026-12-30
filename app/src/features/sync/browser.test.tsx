import { act, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { Peeked, ServerView } from '@/engine/api';
import { platform } from '@/platform';
import { DialogHost } from '@/ui/dialogs';
import { fakeEngine } from '../../../tests/engine';
import { fillWorld } from '../../../tests/world';
import { openConnect } from './ConnectDialog';

const found = {
  server: 's',
  address: 'https://team.test/',
  pin: null,
  unconfirmed: false,
  known: null,
  moved: null,
  browser: true,
};
const page = 'https://team.test/sign-in?state=x';

afterEach(() => vi.restoreAllMocks());

const signed: ServerView = {
  id: 's',
  name: 'team.test',
  address: 'https://team.test/',
  pin: null,
  account: { id: 'a', login: 'an', name: 'An' },
  workspaces: [],
};

async function reachSignIn(wait: () => Promise<ServerView>, more: Partial<Peeked> = {}) {
  const opened = vi.spyOn(platform, 'openExternal').mockResolvedValue();
  const engine = fakeEngine({
    'remote.peek': () => ({ ...found, ...more }),
    'remote.browserStart': () => ({ id: '7', url: page }),
    'remote.browserWait': wait,
    'remote.browserCancel': () => null,
    'remote.workspaces': () => [],
  });
  fillWorld([]);
  render(<DialogHost />);
  void openConnect('https://team.test');
  await userEvent.click(await screen.findByRole('button', { name: 'Next' }));
  return { engine, opened };
}

describe('signing in to a server the computer trusts', () => {
  it('opens the sign-in page in the browser and goes on once the person signs in there', async () => {
    let answer = (_: ServerView) => {};
    const { engine, opened } = await reachSignIn(
      () =>
        new Promise((done) => {
          answer = done;
        }),
    );
    expect(screen.queryByLabelText('Password')).not.toBeInTheDocument();
    await userEvent.click(await screen.findByRole('button', { name: 'Open browser' }));
    expect(opened).toHaveBeenCalledWith(page);
    expect(screen.getByText('Waiting for you to sign in in the browser…')).toBeVisible();
    // A browser that was closed can be opened again on the same page.
    await userEvent.click(screen.getByRole('button', { name: 'Open the page again' }));
    expect(opened).toHaveBeenCalledTimes(2);
    expect(engine.paramsOf('remote.browserStart')).toEqual([
      { server: 's', address: 'https://team.test/' },
    ]);

    act(() => answer(signed));
    await waitFor(() => expect(engine.paramsOf('remote.workspaces')).toEqual([{ server: 's' }]));
    expect(engine.paramsOf('remote.browserCancel')).toEqual([]);
  });

  it('warns first when the place claims to be a server known from elsewhere', async () => {
    const moved = { from: 'https://old.test/', workspaces: ['Orders'] };
    await reachSignIn(() => new Promise(() => {}), { known: 'old.test', moved });
    expect(await screen.findByRole('button', { name: 'Open browser' })).toBeVisible();
    expect(screen.getByText('Server “old.test” is already on this machine.')).toBeVisible();
    expect(screen.getByRole('status')).toHaveTextContent(
      'the one you added at https://old.test/, but its address or certificate has changed.',
    );
    expect(screen.getByRole('status')).toHaveTextContent('Orders will sync with this server.');
  });

  it('gives the waiting up when the box is closed', async () => {
    const { engine } = await reachSignIn(() => new Promise(() => {}));
    await userEvent.click(await screen.findByRole('button', { name: 'Open browser' }));
    await userEvent.click(screen.getByRole('button', { name: 'Cancel' }));
    expect(engine.paramsOf('remote.browserCancel')).toEqual([{ id: '7' }]);
  });

  it('can be done in the app instead, for a one-time code or a browser that will not open', async () => {
    const { engine } = await reachSignIn(() => new Promise(() => {}));
    await userEvent.click(await screen.findByRole('button', { name: 'Open browser' }));
    await userEvent.click(screen.getByRole('button', { name: 'Type the password here' }));
    expect(screen.getByLabelText('Password')).toBeVisible();
    expect(engine.paramsOf('remote.browserCancel')).toEqual([{ id: '7' }]);
  });

  it('says why when it does not work and lets the person try again', async () => {
    await reachSignIn(() => Promise.reject(new Error('nobody signed in within 5 minutes')));
    await userEvent.click(await screen.findByRole('button', { name: 'Open browser' }));
    expect(await screen.findByRole('alert')).toHaveTextContent('Nobody signed in within 5 minutes');
    expect(screen.getByRole('button', { name: 'Open browser' })).toBeEnabled();
  });
});
