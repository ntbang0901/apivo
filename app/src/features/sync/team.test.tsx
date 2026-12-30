import { act, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it } from 'vitest';
import type { LinkState, ServerView, Shared, WorkspaceInfo } from '@/engine/api';
import { openChangePassword } from '@/features/parts/PasswordDialog';
import { useSession } from '@/state/session';
import { DialogHost } from '@/ui/dialogs';
import { ToastHost } from '@/ui/toast';
import { fakeEngine } from '../../../tests/engine';
import { fillWorld } from '../../../tests/world';
import { openConnect } from './ConnectDialog';
import { SyncView } from './SyncView';
import { useSync } from './state';

beforeEach(() => useSync.setState({ state: null }));

const invite = 'apivo://server?at=https://team.test:8443';
const code = `s1p_${'aB3_-'.repeat(8)}xyz`;
const server: ServerView = {
  id: 's',
  name: 'team.test',
  address: 'https://team.test:8443/',
  pin: null,
  account: { id: 'a', login: 'linh', name: 'Linh' },
  workspaces: [],
};
const peeked = {
  server: 's',
  address: server.address,
  pin: null,
  unconfirmed: false,
  known: null,
  browser: false,
  moved: null,
};

const linked = (change: Partial<LinkState> = {}): LinkState => ({
  mode: 'auto',
  phase: 'idle',
  why: null,
  message: null,
  pending: 0,
  questions: 0,
  held: 0,
  syncedAt: null,
  server: { id: 's', name: 'team.test', address: server.address },
  account: 'linh',
  removals: [],
  branch: null,
  asking: [],
  git: false,
  ...change,
});

const open = () =>
  useSession.setState({
    workspace: { id: 'w', name: 'Mine', scratch: false } as WorkspaceInfo,
  });

async function toPassword(login: string, secret: string) {
  render(
    <>
      <DialogHost />
      <ToastHost />
    </>,
  );
  void openConnect(invite);
  await userEvent.click(await screen.findByRole('button', { name: 'Next' }));
  await userEvent.type(await screen.findByLabelText('Username'), login);
  await userEvent.type(screen.getByLabelText('Password'), secret);
  await userEvent.click(screen.getByRole('button', { name: 'Sign in' }));
}

it('a one-time code leads to choosing a password, then to what the team already shares', async () => {
  const engine = fakeEngine({
    'remote.peek': () => peeked,
    'remote.signIn': () => server,
    'remote.workspaces': () => [],
  });
  fillWorld([]);
  open();
  await toPassword('linh', code);
  expect(await screen.findByRole('dialog', { name: 'Choose your password' })).toBeVisible();
  // Nothing has been sent yet: the code is only spent with the password.
  expect(engine.paramsOf('remote.signIn')).toEqual([]);
  const submit = screen.getByRole('button', { name: 'Sign in' });
  await userEvent.type(screen.getByLabelText('New password'), 'mật khẩu của Linh 🌿');
  await userEvent.type(screen.getByLabelText('New password again'), 'mật khẩu của Lan 🌿🌿');
  expect(screen.getByText("The two passwords don't match")).toBeVisible();
  expect(submit).toBeDisabled();
  await userEvent.clear(screen.getByLabelText('New password again'));
  await userEvent.type(screen.getByLabelText('New password again'), 'mật khẩu của Linh 🌿');
  await userEvent.click(submit);
  // A newcomer is offered the download first, though their own workspace could be uploaded.
  expect(await screen.findByRole('radio', { name: 'Download' })).toBeChecked();
  expect(engine.paramsOf('remote.choosePassword')).toEqual([
    {
      server: 's',
      address: server.address,
      pin: null,
      login: 'linh',
      code,
      password: 'mật khẩu của Linh 🌿',
    },
  ]);
  expect(engine.paramsOf('remote.signIn')).toMatchObject([{ password: 'mật khẩu của Linh 🌿' }]);
  await userEvent.click(screen.getByRole('button', { name: 'Cancel' }));
});

it('a spent code is said where the password is chosen, and Back keeps what was typed', async () => {
  fakeEngine({
    'remote.peek': () => peeked,
    'remote.choosePassword': () =>
      Promise.reject(new Error('the one-time code is wrong, already used or expired')),
  });
  fillWorld([]);
  await toPassword('linh', code);
  await userEvent.type(await screen.findByLabelText('New password'), 'a long enough password');
  await userEvent.type(screen.getByLabelText('New password again'), 'a long enough password');
  await userEvent.click(screen.getByRole('button', { name: 'Sign in' }));
  expect(await screen.findByRole('alert')).toHaveTextContent('one-time code is wrong');
  await userEvent.click(screen.getByRole('button', { name: 'Back' }));
  expect(screen.getByLabelText('Username')).toHaveValue('linh');
  await userEvent.click(screen.getByRole('button', { name: 'Cancel' }));
});

it('uploading a workspace shares it with the team unless chosen otherwise', async () => {
  const engine = fakeEngine({
    'remote.peek': () => peeked,
    'remote.signIn': () => server,
    'remote.workspaces': () => [],
    'sync.preview': () => ({ here: 2, there: 0, same: 0, differ: 0 }),
    'sync.connect': () => linked(),
  });
  fillWorld([]);
  open();
  await toPassword('linh', 'an ordinary password');
  const access = await screen.findByRole('combobox', { name: 'Who can open it' });
  expect(access).toHaveTextContent('Team can edit');
  await userEvent.click(access);
  await userEvent.click(await screen.findByRole('option', { name: /Private/ }));
  await userEvent.click(screen.getByRole('button', { name: 'Upload' }));
  await screen.findByText('Connected to the server');
  expect(engine.paramsOf('sync.connect')).toEqual([{ server: 's', access: 'private' }]);
});

describe('who can open the connected workspace', () => {
  const view = (canChange: boolean) =>
    fakeEngine({
      'sync.state': () => linked(),
      'sync.log': () => [],
      'trash.list': () => [],
      'sync.removedBeside': () => [],
      'sync.access': () => ({ access: 'teamView', canChange }),
      'sync.setAccess': ({ access }) => ({ access, canChange }),
    });

  it('its admin changes it from the Sync section', async () => {
    const engine = view(true);
    fillWorld([]);
    open();
    useSync.setState({ state: linked() });
    render(<SyncView />);
    const access = await screen.findByRole('combobox', { name: 'Who can open it' });
    expect(access).toHaveTextContent('Team can view');
    await userEvent.click(access);
    await userEvent.click(await screen.findByRole('option', { name: /Team can edit/ }));
    expect(engine.paramsOf('sync.setAccess')).toEqual([{ access: 'teamEdit' }]);
    expect(access).toHaveTextContent('Team can edit');
  });

  it('an answer from before the change does not bring the old choice back', async () => {
    let answerLate = (_: Shared) => {};
    let reads = 0;
    fakeEngine({
      'sync.state': () => linked(),
      'sync.log': () => [],
      'trash.list': () => [],
      'sync.removedBeside': () => [],
      'sync.access': () => {
        reads += 1;
        if (reads === 1) return { access: 'teamEdit', canChange: true };
        return new Promise<Shared>((resolve) => {
          answerLate = resolve;
        });
      },
      'sync.setAccess': ({ access }) => ({ access, canChange: true }),
    });
    fillWorld([]);
    open();
    useSync.setState({ state: linked() });
    render(<SyncView />);
    const access = await screen.findByRole('combobox', { name: 'Who can open it' });
    act(() => useSync.setState({ state: linked({ syncedAt: 1 }) }));
    await waitFor(() => expect(reads).toBe(2));
    await userEvent.click(access);
    await userEvent.click(await screen.findByRole('option', { name: /Private/ }));
    await waitFor(() => expect(access).toHaveTextContent('Private'));
    await act(async () => answerLate({ access: 'teamEdit', canChange: true }));
    expect(access).toHaveTextContent('Private');
  });

  it('others only read it', async () => {
    view(false);
    fillWorld([]);
    open();
    useSync.setState({ state: linked() });
    render(<SyncView />);
    expect(await screen.findByText('Who can open it: Team can view')).toBeVisible();
    expect(screen.queryByRole('combobox', { name: 'Who can open it' })).toBeNull();
  });
});

it('changing the password asks for the current one and says why it was refused', async () => {
  let refused = true;
  const engine = fakeEngine({
    'remote.changePassword': () => (refused ? Promise.reject(new Error('wrong password')) : null),
  });
  fillWorld([]);
  render(
    <>
      <DialogHost />
      <ToastHost />
    </>,
  );
  void openChangePassword(server);
  await userEvent.type(await screen.findByLabelText('Current password'), 'the old one');
  await userEvent.type(screen.getByLabelText('New password'), 'short');
  await userEvent.type(screen.getByLabelText('New password again'), 'short');
  const submit = screen.getByRole('button', { name: 'Change password' });
  expect(submit).toBeDisabled();
  await userEvent.type(screen.getByLabelText('New password'), ' and longer');
  await userEvent.type(screen.getByLabelText('New password again'), ' and longer');
  await userEvent.click(submit);
  expect(await screen.findByRole('alert')).toHaveTextContent('Wrong password');
  refused = false;
  await userEvent.click(submit);
  await screen.findByText('Password changed');
  expect(engine.paramsOf('remote.changePassword')).toHaveLength(2);
  expect(engine.paramsOf('remote.changePassword')[1]).toEqual({
    server: 's',
    old: 'the old one',
    new: 'short and longer',
  });
});
