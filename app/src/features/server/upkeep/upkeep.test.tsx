import { render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import type { BackupCopies, ServerSettings, ServerStatus, ServerView } from '@/engine/api';
import { platform } from '@/platform';
import { HeldIn } from '@/state/held';
import { DialogHost } from '@/ui/dialogs';
import { ToastHost } from '@/ui/toast';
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
    {
      id: 'backup-disk',
      ok: false,
      message: 'backups are kept on the same disk as the data',
      fix: 'download them',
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
      <ToastHost />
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

  it('tells the owner on the overview how the disk, the backups and the checks are', async () => {
    const overview = {
      version: '0.2.9',
      runningFor: 1,
      people: 1,
      invited: 0,
      turnedOff: 0,
      online: [],
      workspaces: [],
      keysExpiring: 0,
    };
    const backups = { ...status.backups, files: [] };
    let now: ServerStatus = { ...status, backups };
    open('owner', { 'remote.overview': () => overview, 'remote.upkeep': () => now });
    const card = async (name: string) => (await screen.findByText(name)).parentElement;
    expect(await card('Free disk')).toHaveTextContent('Free disk4.66 GBof 9.31 GB');
    expect(await card('Last backup')).toHaveTextContent('Last backupNone yet');
    expect(await card('Last error')).toHaveTextContent('Last errorNone recently');
    // The reminder above the page already says that no copy left the server.
    expect(await card('Health checks')).toHaveTextContent('Health checks1 of 2 passed');
    const at = Date.now() - 5 * 60_000;
    now = {
      ...status,
      backups: { ...backups, files: [{ name: 'a', at, bytes: 1, sound: true }] },
      errors: [{ at, message: 'the disk is full', request: null }],
    };
    await userEvent.click(screen.getByRole('button', { name: 'Refresh' }));
    await waitFor(async () => {
      expect(await card('Last backup')).toHaveTextContent('Last backup5 minutes ago');
      expect(await card('Last error')).toHaveTextContent('Last error5 minutes ago');
    });
  });

  it('shows nothing about the disk on the overview of someone who is not the owner', async () => {
    open('admin', {
      'remote.overview': () => ({
        version: '0.2.9',
        runningFor: 1,
        people: 1,
        invited: 0,
        turnedOff: 0,
        online: [],
        workspaces: [],
        keysExpiring: 0,
      }),
    });
    await screen.findByText('Online now');
    expect(screen.queryByText('Free disk')).not.toBeInTheDocument();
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
    const page = screen.getByRole('region', { name: 'Overview' });
    await waitFor(() => expect(within(page).getByRole('heading', { level: 2 })).toHaveFocus());
    await userEvent.click(await screen.findByRole('button', { name: 'Undo' }));
    await waitFor(() =>
      expect(engine.paramsOf('remote.setUpkeepSettings')).toContainEqual({
        server: 's',
        remind: true,
      }),
    );
  });

  it('keeps every line in its place once a backup has left the server', async () => {
    platform.pickSavePath = async () => '/copies/x.apivobackup';
    platform.reveal = vi.fn(async () => {});
    let left = false;
    open('owner', {
      'remote.upkeep': () => ({
        ...status,
        checks: status.checks.map((check) =>
          left ? { ...check, ok: true, message: 'fine now', fix: null } : check,
        ),
      }),
      'remote.downloadBackup': () => {
        left = true;
        return { path: '/copies/x.apivobackup', bytes: 1024 };
      },
    });
    const page = await operations();
    expect(within(page).getByText('1 of 2 checks passed.')).toBeVisible();
    await userEvent.click(within(page).getByRole('button', { name: 'Download newest…' }));
    expect(await screen.findByText(/A backup has left this server/)).toBeVisible();
    expect(within(page).getByText('All 2 checks passed.')).toBeVisible();
    expect(within(page).getByText('Where backups are kept')).toBeVisible();
    expect(within(page).getByText('No longer a problem.')).toBeVisible();
    await userEvent.click(screen.getByRole('button', { name: 'Show file' }));
    expect(platform.reveal).toHaveBeenCalledWith('/copies/x.apivobackup');
    const line = screen.getByText(/A backup has left this server/).closest('[role=status]');
    await userEvent.click(within(line as HTMLElement).getByRole('button', { name: 'Close' }));
    expect(screen.queryByText(/A backup has left this server/)).not.toBeInTheDocument();
  });

  it('shows what is wrong and which backup does not open', async () => {
    open('owner');
    const page = await operations();
    expect(await within(page).findByText('Where backups are kept')).toBeVisible();
    expect(within(page).getByText("Doesn't open")).toBeVisible();
    // The line above every page says that one, with what to do about it.
    expect(within(page).queryByText('Copies elsewhere')).not.toBeInTheDocument();
    expect(within(page).getByText(/None has been copied off the server yet/)).toBeVisible();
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
    // What was typed stays for another try, on this page and after a look at another one.
    expect(field).toHaveValue('1');
    await userEvent.type(field, '{Backspace}{Escape}');
    expect(field).toHaveValue('90');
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
    const copies = within(page).getByRole('region', { name: 'Copies on this computer' });
    expect(await within(copies).findByText(/1970/)).not.toHaveTextContent('·');
  });

  const copying: BackupCopies = {
    folder: '/copies',
    keep: 7,
    doneAt: 1,
    file: 'apivo-1.apivobackup',
    error: null,
    stopped: false,
  };

  it('saves how many copies to keep once, and Escape takes the typing back', async () => {
    const engine = open('owner', {
      'remote.backupCopies': () => copying,
      'remote.keepBackupCopies': () => copying,
    });
    const page = await operations();
    const count = await within(page).findByRole('textbox', { name: 'Copies to keep' });
    await userEvent.clear(count);
    await userEvent.type(count, '3{Escape}');
    expect(count).toHaveValue('7');
    await userEvent.tab();
    expect(engine.paramsOf('remote.keepBackupCopies')).toEqual([]);
    await userEvent.clear(count);
    await userEvent.type(count, '3{Enter}');
    await userEvent.tab();
    await waitFor(() => expect(count).toHaveValue('7'));
    expect(engine.paramsOf('remote.keepBackupCopies')).toEqual([
      { server: 's', folder: '/copies', keep: 3 },
    ]);
  });

  it('answers a copy asked for, also when there was nothing new to copy', async () => {
    let file = 'apivo-1.apivobackup';
    open('owner', {
      'remote.backupCopies': () => ({ ...copying, file }),
      'remote.copyBackupNow': () => ({ ...copying, file }),
    });
    const page = await operations();
    const now = await within(page).findByRole('button', { name: 'Copy now' });
    await userEvent.click(now);
    expect(await screen.findByText('The newest backup is already here')).toBeVisible();
    file = 'apivo-2.apivobackup';
    await userEvent.click(now);
    expect(await screen.findByText('Copied the newest backup')).toBeVisible();
    expect(within(page).getByText(/apivo-2/)).toBeVisible();
  });

  it('keeps the keyboard and the typed days through a save and another page', async () => {
    let now = settings;
    open('owner', {
      'remote.upkeepSettings': () => now,
      'remote.setUpkeepSettings': () => {
        now = { ...settings, sessionMax: { days: 200, from: 'app' } };
        return now;
      },
    });
    const page = await operations();
    const longest = await within(page).findByRole('textbox', { name: 'Always sign out after' });
    await userEvent.clear(longest);
    await userEvent.type(longest, '200{Enter}');
    expect(await within(page).findByText('Changed here')).toBeVisible();
    expect(longest).toHaveFocus();
    expect(longest).toHaveValue('200');

    const idle = within(page).getByRole('textbox', { name: 'Sign out when unused for' });
    await userEvent.clear(idle);
    await userEvent.type(idle, '1');
    expect(within(page).getByText('day')).toBeVisible();
    await userEvent.click(screen.getByRole('button', { name: 'My account' }));
    const again = await operations();
    const field = await within(again).findByRole('textbox', { name: 'Sign out when unused for' });
    expect(field).toHaveValue('1');
    await userEvent.type(field, '{Backspace}{Escape}');
    expect(field).toHaveValue('30');
    expect(within(again).getByRole('button', { name: 'Save' })).toHaveAttribute(
      'aria-disabled',
      'true',
    );
  });

  it('says which number is wrong before asking the server', async () => {
    const engine = open('owner');
    const page = await operations();
    const longest = await within(page).findByRole('textbox', { name: 'Always sign out after' });
    await userEvent.clear(longest);
    await userEvent.type(longest, '10{Enter}');
    expect(longest).toBeInvalid();
    expect(longest).toHaveAccessibleDescription('Must be at least 30');
    expect(engine.paramsOf('remote.setUpkeepSettings')).toEqual([]);
    await userEvent.type(longest, '{Escape}');
    expect(longest).toBeValid();
    expect(longest).toHaveAccessibleDescription('Default');
  });

  it('reads everything on the page again when refreshed', async () => {
    const engine = open('owner');
    const page = await operations();
    await within(page).findByRole('button', { name: 'Save' });
    const refresh = within(page).getByRole('button', { name: 'Refresh' });
    await waitFor(() => expect(refresh).not.toHaveAttribute('aria-disabled'));
    const before = engine.paramsOf('remote.upkeepSettings').length;
    await userEvent.click(refresh);
    expect(engine.paramsOf('remote.upkeepSettings')).toHaveLength(before + 1);
  });
});
