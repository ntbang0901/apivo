import { execFileSync } from 'node:child_process';
import { mkdtemp, readdir, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import type { Locator, Page } from '@playwright/test';
import { test as base, expect } from './app';
import { type Bridge, commandLine } from './bridge';
import { type SyncServer, startSyncServer } from './syncServer';

const test = base.extend<{ team: SyncServer; folder: string }>({
  // biome-ignore lint/correctness/noEmptyPattern: Playwright requires the first parameter to be an object
  team: async ({}, use) => {
    const server = await startSyncServer();
    await use(server);
    await server.remove();
  },
  // biome-ignore lint/correctness/noEmptyPattern: as above
  folder: async ({}, use) => {
    const folder = await mkdtemp(join(tmpdir(), 'apivo-copies-'));
    await use(folder);
    await rm(folder, { recursive: true, force: true });
  },
});

/** What the server's own program says about a backup file; it throws on a damaged one. */
const check = (file: string) =>
  execFileSync(join(dirname(commandLine), 'apivo-server'), ['check-backup', file], {
    encoding: 'utf8',
  });

/** Signs in and opens the Operations page of the server. Returns the server's ID. */
async function openOperations(
  bridge: Bridge,
  page: Page,
  openApp: () => Promise<unknown>,
  team: SyncServer,
) {
  const { server, address, pin } = await bridge.call('remote.peek', { text: team.invite });
  const { login, password } = team;
  await bridge.call('remote.signIn', { server, address, pin, login, password, stay: true });
  await openApp();
  await page.keyboard.press('ControlOrMeta+Shift+P');
  await page
    .getByRole('dialog', { name: 'Quick search' })
    .getByRole('combobox')
    .fill('> Manage server');
  await page.keyboard.press('Enter');
  const sections = page.getByRole('navigation', { name: 'Server sections' });
  await sections.getByRole('button', { name: 'Operations', exact: true }).click();
  return server;
}

/** The browser has no file dialog, so the app asks for the path. */
async function givePath(page: Page, title: string, path: string) {
  const asked = page.getByRole('dialog', { name: title });
  await asked.getByRole('textbox', { name: 'Full path' }).fill(path);
  await page.keyboard.press('Enter');
  await expect(asked).toBeHidden();
}

test('a week without a copy elsewhere is said on every page, until another way is named', async ({
  bridge,
  page,
  workspace: _,
  openApp,
  team,
}) => {
  test.setTimeout(90_000);
  // The server counts the week from its first account.
  await team.stop();
  const aged = 'UPDATE account SET created_at = created_at - 10 * 86400000';
  execFileSync('sqlite3', [join(team.data, 'server.db'), aged]);
  await team.start();
  await openOperations(bridge, page, openApp, team);
  const said = page.getByText(/No backup has left this server/);
  await page
    .getByRole('navigation', { name: 'Server sections' })
    .getByRole('button', { name: 'My account', exact: true })
    .click();
  await expect(said).toBeVisible();
  await page.getByRole('button', { name: 'I have another way' }).click();
  await expect(said).toBeHidden();
});

test('nothing moves while a backup leaves the server, and the keyboard stays where it was', async ({
  bridge,
  page,
  workspace: _,
  openApp,
  team,
  folder,
}) => {
  test.setTimeout(90_000);
  await team.stop();
  const aged = 'UPDATE account SET created_at = created_at - 10 * 86400000';
  execFileSync('sqlite3', [join(team.data, 'server.db'), aged]);
  await team.start();
  await openOperations(bridge, page, openApp, team);
  const operations = page.getByRole('region', { name: 'Operations', exact: true });
  const newest = operations.getByRole('button', { name: 'Download newest…' });
  // Once painted: the page is scrolled back in the same frame as the line goes, so nobody sees the
  // moment in between.
  const placeOf = (what: Locator) =>
    what.evaluate(
      (one) =>
        new Promise<number>((done) => {
          requestAnimationFrame(() => setTimeout(() => done(one.getBoundingClientRect().y)));
        }),
    );
  await expect(operations.getByRole('button', { name: 'Save' })).toBeVisible();
  const before = await placeOf(newest);
  await newest.focus();
  await page.keyboard.press('Enter');
  await givePath(page, 'Save the backup', join(folder, 'one.apivobackup'));
  const asked = page.getByRole('dialog', { name: 'Confirm your password' });
  await asked.getByLabel('Password').fill(team.password);
  await page.keyboard.press('Enter');
  await expect(page.getByText(/A backup has left this server/)).toBeVisible();
  expect(await placeOf(newest)).toBe(before);
  await expect(newest).toBeFocused();

  // The line above the page goes away; what is read further down stays.
  const remind = operations.getByRole('switch', { name: /Remind me/ });
  await operations.evaluate((one) => {
    one.scrollTop = 100;
  });
  const scrolled = await placeOf(remind);
  const said = page.getByRole('status').filter({ hasText: 'A backup has left this server' });
  await said.getByRole('button', { name: 'Close' }).click();
  await expect(page.getByText(/A backup has left this server/)).toBeHidden();
  expect(Math.abs((await placeOf(remind)) - scrolled)).toBeLessThan(1);

  const longest = operations.getByRole('textbox', { name: 'Always sign out after' });
  await longest.fill('200');
  await page.keyboard.press('Tab');
  const save = operations.getByRole('button', { name: 'Save' });
  await expect(save).toBeFocused();
  await page.keyboard.press('Enter');
  await expect(operations.getByText('Changed here')).toBeVisible();
  await expect(save).toBeFocused();
});

test('the owner backs up, keeps a daily copy, and is told when its key stops working', async ({
  bridge,
  page,
  workspace: _,
  openApp,
  team,
  folder,
}) => {
  test.setTimeout(90_000);
  const server = await openOperations(bridge, page, openApp, team);
  const password = team.password;
  const operations = page.getByRole('region', { name: 'Operations', exact: true });
  // A new server has made its first backup by itself.
  const rows = operations.getByRole('row', { name: /\d{4}/ });
  await expect(rows).toHaveCount(1);
  await operations.getByRole('button', { name: 'Back up now' }).click();
  await expect(page.getByText('Backed the server up')).toBeVisible();

  const daily = operations.getByRole('switch', { name: /every day/ });
  await daily.click();
  await givePath(page, 'Folder for the copies', folder);
  const asked = page.getByRole('dialog', { name: 'Confirm your password' });
  await asked.getByLabel('Password').fill(password);
  await asked.getByRole('button', { name: 'Confirm' }).click();
  await expect(asked).toBeHidden();
  await expect(daily).toBeChecked();
  await expect(operations).toContainText(/Last copy.*apivo-/);
  const [copy = ''] = await readdir(folder);
  expect(copy).toMatch(/^apivo-.*\.apivobackup$/);
  check(join(folder, copy));

  const chosen = join(folder, 'by-hand.apivobackup');
  await operations.getByRole('button', { name: 'Download newest…' }).click();
  await givePath(page, 'Save the backup', chosen);
  await expect(page.getByText(chosen)).toBeVisible();
  check(chosen);
  await expect(operations).toContainText('Last copied off the server');

  const keys = await bridge.call('remote.keys', { server, team: false });
  const ids = keys.map((key) => key.id);
  await bridge.call('remote.revokeKeys', { server, ids, all: false, confirm: '' });
  await operations.getByRole('button', { name: 'Copy now' }).click();
  await expect(operations).toContainText('Stopped downloading backups');
  await expect(daily).not.toBeChecked();
});

test('a shorter history says what goes, asks for the password and stays after a reload', async ({
  bridge,
  page,
  workspace: _,
  openApp,
  team,
}) => {
  test.setTimeout(90_000);
  await openOperations(bridge, page, openApp, team);
  const kept = page.getByRole('region', { name: 'How long things are kept' });
  const history = kept.getByRole('textbox', { name: 'Earlier versions and deleted items' });
  await history.fill('30');
  await kept.getByRole('button', { name: 'Save' }).click();
  const said = page.getByRole('dialog', { name: 'Keep them for a shorter time?' });
  await expect(said).toContainText('older than 30 days are removed. Nothing is that old yet.');
  await said.getByRole('button', { name: 'Shorten' }).click();
  const asked = page.getByRole('dialog', { name: 'Confirm your password' });
  await asked.getByLabel('Password').fill(team.password);
  await page.keyboard.press('Enter');
  await expect(page.getByText('Saved', { exact: true })).toBeVisible();
  await expect(kept).toContainText('Changed here');
  await page.reload();
  await expect(history).toHaveValue('30');
});
