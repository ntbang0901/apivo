import { render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it } from 'vitest';
import type { BackupCopies, ServerSettings, ServerStatus, ServerView } from '@/engine/api';
import { platform } from '@/platform';
import { HeldIn } from '@/state/held';
import { DialogHost } from '@/ui/dialogs';
import { fakeEngine } from '../../../../tests/engine';
import { fillWorld } from '../../../../tests/world';
import { ServerTab } from '../ServerTab';

const server: ServerView = {
  id: 's',
  name: 'team.test',
  address: 'https://team.test/',
  pin: null,
  account: { id: 'a', login: 'linh', name: 'Linh' },
  workspaces: [],
};

const status: ServerStatus = {
  version: '0.2.9',
  runningFor: 3_600_000,
  address: 'https://team.test/',
  memory: null,
  diskFree: 5e9,
  diskTotal: 1e10,
  dataBytes: 2048,
  people: 1,
  workspaces: 1,
  backups: {
    automatic: true,
    folder: '/var/lib/apivo/backups',
    bytes: 1024,
    files: [{ name: 'apivo-20261230-030000.apivobackup', at: 0, bytes: 1024, sound: false }],
    failure: null,
    leftAt: null,
    remind: true,
  },
  errors: [],
  checks: [
    { id: 'database', ok: true, message: 'the database is sound', fix: null },
    {
      id: 'off-site',
      ok: false,
      message: 'no backup has left this server in the last seven days',
      fix: 'download one in the app',
    },
  ],
};

const days = (count: number) => ({ days: count, from: 'default' as const });
const settings: ServerSettings = {
  history: days(90),
  audit: days(365),
  sessionIdle: days(30),
  sessionMax: days(90),
  wouldForget: null,
};

type Handlers = Parameters<typeof fakeEngine>[0];

const tab = { id: 's', kind: 'server' } as never;

function open(role: string, more: Handlers = {}) {
  const engine = fakeEngine({
    'remote.list': () => [server],
    'remote.account': () => ({
      login: 'linh',
      name: 'Linh',
      role,
      manages: true,
      twoFactor: false,
      recoveryLeft: 0,
      email: null,
      sendsMail: false,
      lowDisk: false,
    }),
    'remote.keys': () => [],
    'remote.upkeep': () => status,
    'remote.upkeepSettings': () => settings,
    'remote.backupCopies': () => null,
    ...more,
  });
  fillWorld([]);
  render(
    <>
      <DialogHost />
      <HeldIn value={tab}>
        <ServerTab tab={tab} />
      </HeldIn>
    </>,
  );
  return engine;
}

async function operations() {
  const nav = await screen.findByRole('navigation', { name: 'Server sections' });
  await userEvent.click(within(nav).getByRole('button', { name: 'Operations' }));
  return screen.findByRole('region', { name: 'Operations' });
}

describe('looking after a server', () => {
  it('is offered to the owner only', async () => {
    const engine = open('admin');
    const nav = await screen.findByRole('navigation', { name: 'Server sections' });
    expect(within(nav).queryByRole('button', { name: 'Operations' })).not.toBeInTheDocument();
    expect(screen.queryByText(/No backup has left/)).not.toBeInTheDocument();
    expect(engine.paramsOf('remote.upkeep')).toEqual([]);
  });

  it('reminds the owner that no backup left, until they say they have another way', async () => {
    let remind = true;
    const engine = open('owner', {
      'remote.upkeep': () => ({ ...status, checks: remind ? status.checks : [] }),
      'remote.setUpkeepSettings': () => {
        remind = false;
        return settings;
      },
    });
    await screen.findByText(/No backup has left this server/);
    await userEvent.click(screen.getByRole('button', { name: 'I have another way' }));
    await waitFor(() =>
      expect(screen.queryByText(/No backup has left this server/)).not.toBeInTheDocument(),
    );
    expect(engine.paramsOf('remote.setUpkeepSettings')).toEqual([{ server: 's', remind: false }]);
  });

  it('shows what is wrong and which backup does not open', async () => {
    open('owner');
    const page = await operations();
    expect(await within(page).findByText('Copies elsewhere')).toBeVisible();
    expect(within(page).getByText("Doesn't open")).toBeVisible();
    expect(within(page).getByText(/None has been copied away yet/)).toBeVisible();
  });

  it('says the daily copies stopped, and turns them on again into the same folder', async () => {
    const stopped: BackupCopies = {
      folder: '/copies',
      keep: 3,
      doneAt: null,
      file: null,
      error: 'the server no longer takes the key for this: it was revoked or has expired',
      stopped: true,
    };
    const engine = open('owner', {
      'remote.backupCopies': () => stopped,
      'remote.keepBackupCopies': () => ({ ...stopped, stopped: false, error: null }),
    });
    const page = await operations();
    expect(await within(page).findByText(/Stopped downloading backups/)).toBeVisible();
    await userEvent.click(within(page).getByRole('button', { name: 'Turn on again' }));
    await waitFor(() =>
      expect(engine.paramsOf('remote.keepBackupCopies')).toEqual([
        { server: 's', folder: '/copies', keep: 3 },
      ]),
    );
  });

  it('asks where the copies go when the daily download is switched on', async () => {
    platform.pickFolder = async () => '/copies';
    const engine = open('owner', {
      'remote.keepBackupCopies': () => ({
        folder: '/copies',
        keep: 7,
        doneAt: null,
        file: null,
        error: null,
        stopped: false,
      }),
    });
    const page = await operations();
    await userEvent.click(await within(page).findByRole('switch', { name: /every day/ }));
    await waitFor(() =>
      expect(engine.paramsOf('remote.keepBackupCopies')).toEqual([
        { server: 's', folder: '/copies', keep: 7 },
      ]),
    );
  });

  it('says how much a shorter history removes before removing it', async () => {
    const engine = open('owner', {
      'remote.setUpkeepSettings': () => ({
        ...settings,
        wouldForget: { versions: 12, items: 1, workspaces: 0 },
      }),
    });
    const page = await operations();
    const field = await within(page).findByRole('textbox', {
      name: 'Earlier versions and deleted items',
    });
    await userEvent.clear(field);
    await userEvent.type(field, '30');
    await userEvent.click(within(page).getByRole('button', { name: 'Save' }));
    const dialog = await screen.findByRole('dialog');
    expect(dialog).toHaveTextContent(
      'Earlier versions and deleted items older than 30 days are removed. ' +
        'Right now that is 12 earlier versions, 1 deleted item.',
    );
    expect(engine.paramsOf('remote.setUpkeepSettings')).toEqual([
      { server: 's', history: 30, dryRun: true },
    ]);
    await userEvent.click(within(dialog).getByRole('button', { name: 'Shorten' }));
    await waitFor(() =>
      expect(engine.paramsOf('remote.setUpkeepSettings')).toContainEqual({
        server: 's',
        history: 30,
      }),
    );
  });

  it('asks before shortening the history even when nothing is that old yet', async () => {
    const engine = open('owner', {
      'remote.setUpkeepSettings': () => ({
        ...settings,
        wouldForget: { versions: 0, items: 0, workspaces: 0 },
      }),
    });
    const page = await operations();
    const field = await within(page).findByRole('textbox', {
      name: 'Earlier versions and deleted items',
    });
    await userEvent.clear(field);
    await userEvent.type(field, '1');
    await userEvent.click(within(page).getByRole('button', { name: 'Save' }));
    const dialog = await screen.findByRole('dialog');
    expect(dialog).toHaveTextContent('older than 1 day are removed. Nothing is that old yet.');
    await userEvent.click(within(dialog).getByRole('button', { name: 'Cancel' }));
    expect(engine.paramsOf('remote.setUpkeepSettings')).toHaveLength(1);
  });

  it('tells who can read a backup and what the recovery code is for', async () => {
    open('owner');
    const page = await operations();
    expect(await within(page).findByText(/can read the team's collections/)).toBeVisible();
    expect(within(page).queryByText(/opens only with the recovery code/)).not.toBeInTheDocument();
  });

  it('names no file when the folder already had the newest backup', async () => {
    const already: BackupCopies = {
      folder: '/copies',
      keep: 7,
      doneAt: 1,
      file: null,
      error: null,
      stopped: false,
    };
    open('owner', { 'remote.backupCopies': () => already });
    const page = await operations();
    expect(await within(page).findByText(/^Last copy .*\.$/)).toBeVisible();
  });
});
