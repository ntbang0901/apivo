import { createHmac } from 'node:crypto';
import { readFile } from 'node:fs/promises';
import { join } from 'node:path';
import type { Locator, Page } from '@playwright/test';
import { test as base, expect } from './app';
import { type Bridge, startBridge } from './bridge';
import { type SyncServer, startSyncServer } from './syncServer';

const test = base.extend<{ team: SyncServer; second: Bridge }>({
  // biome-ignore lint/correctness/noEmptyPattern: Playwright requires the first parameter to be an object
  team: async ({}, use) => {
    const server = await startSyncServer();
    await use(server);
    await server.remove();
  },
  // biome-ignore lint/correctness/noEmptyPattern: as above
  second: async ({}, use) => {
    const bridge = await startBridge();
    await use(bridge);
    await bridge.stop();
  },
});

/** Signs a machine in the way the app does, without its screens. Returns the ID of the server. */
async function signIn(who: Bridge, team: SyncServer, login: string, password: string) {
  const { server, address, pin } = await who.call('remote.peek', { text: team.invite });
  await who.call('remote.signIn', { server, address, pin, login, password, stay: true });
  return server;
}

async function run(page: Page, command: string) {
  await page.keyboard.press('ControlOrMeta+Shift+P');
  await page
    .getByRole('dialog', { name: 'Quick search' })
    .getByRole('combobox')
    .fill(`> ${command}`);
  await page.keyboard.press('Enter');
}

const section = async (page: Page, name: string) => {
  await page
    .getByRole('navigation', { name: 'Server sections' })
    .getByRole('button', { name, exact: true })
    .click();
  return page.getByRole('region', { name, exact: true });
};

/** The server asks for the password again before a change, the first time. */
async function confirmPassword(page: Page, password: string) {
  const asked = page.getByRole('dialog', { name: 'Confirm your password' });
  await asked.getByLabel('Password').fill(password);
  await asked.getByRole('button', { name: 'Confirm' }).click();
  await expect(asked).toBeHidden();
}

/** Keeps what the app copies, so the test never touches the clipboard of this machine. */
const keepCopies = (page: Page) =>
  page.addInitScript(() => {
    navigator.clipboard.writeText = async () => {};
  });

test('the owner adds a teammate, watches them join, and turns them off', async ({
  bridge,
  page,
  workspace: _,
  openApp,
  team,
  second,
}) => {
  test.setTimeout(90_000);
  await signIn(bridge, team, team.login, team.password);
  await keepCopies(page);
  await openApp();
  await run(page, 'Manage server');

  const overview = page.getByRole('region', { name: 'Overview', exact: true });
  await expect(overview).toContainText('Version');

  const members = await section(page, 'Members');
  await members.getByRole('button', { name: 'Add member…' }).click();
  const add = page.getByRole('dialog', { name: 'Add member' });
  await add.getByRole('textbox', { name: 'Username' }).fill('linh');
  await add.getByRole('textbox', { name: 'Full name' }).fill('Linh Trần 😀');
  await add.getByRole('button', { name: 'Add member' }).click();
  await confirmPassword(page, team.password);
  const invitation = page.getByRole('dialog', { name: 'Send this to linh' });
  const code = (await invitation.getByText(/^s1p_/).textContent()) ?? '';
  await invitation.getByRole('button', { name: 'Copy message' }).click();
  await invitation.getByRole('button', { name: 'Done' }).click();
  await expect(invitation).toBeHidden();

  await members.getByRole('radio', { name: 'Invited (1)' }).click();
  await expect(members.getByRole('row', { name: 'Linh Trần 😀' })).toContainText('Invited');

  // Linh joins from her own machine with the one-time code.
  const { server, address, pin } = await second.call('remote.peek', { text: team.invite });
  const chosen = 'linh keeps a long passphrase';
  await second.call('remote.choosePassword', {
    server,
    address,
    pin,
    login: 'linh',
    code,
    password: chosen,
  });
  await signIn(second, team, 'linh', chosen);

  await section(page, 'Overview');
  await section(page, 'Members');
  await members.getByRole('radio', { name: 'Members (2)' }).click();
  const linh = members.getByRole('row', { name: 'Linh Trần 😀' });
  await expect(linh).toContainText('Seen');

  await linh.getByRole('button', { name: 'Actions for Linh Trần 😀' }).click();
  await page.getByRole('menuitem', { name: 'Turn off account…' }).click();
  const off = page.getByRole('dialog', { name: 'Turn off the account of Linh Trần 😀?' });
  await expect(off).toContainText("the app can't remove them");
  await off.getByRole('button', { name: 'Turn off account' }).click();
  await expect(linh).toContainText('Turned off');
  await expect(second.call('remote.account', { server })).rejects.toThrow();
});

test('a pipeline gets an account of its own, which a developer cannot manage', async ({
  bridge,
  page,
  workspace: _,
  openApp,
  team,
  second,
  playwright,
}) => {
  test.setTimeout(90_000);
  const server = await signIn(bridge, team, team.login, team.password);
  await keepCopies(page);
  await openApp();
  await run(page, 'Manage server');

  const services = await section(page, 'Service accounts');
  await services.getByRole('button', { name: 'New service account…' }).click();
  const form = page.getByRole('dialog', { name: 'New service account' });
  await form.getByRole('textbox', { name: 'Account name' }).fill('CI đơn hàng 🚀');
  await form.getByRole('button', { name: 'Create account' }).click();
  await confirmPassword(page, team.password);
  const account = services.getByRole('row', { name: 'CI đơn hàng 🚀' });
  await expect(account).toContainText('Developer');

  await account.getByRole('button', { name: 'Actions for CI đơn hàng 🚀' }).click();
  await page.getByRole('menuitem', { name: 'New key…' }).click();
  const key = page.getByRole('dialog', { name: 'New key for CI đơn hàng 🚀' });
  await key.getByRole('textbox', { name: 'Key name' }).fill('pipeline');
  await key.getByRole('button', { name: 'Create key' }).click();
  const shown = page.getByRole('dialog', { name: /^Copy the key/ });
  const token = (await shown.getByText(/^s1k_/).textContent()) ?? '';
  await shown.getByRole('button', { name: 'Copy key' }).click();
  await shown.getByRole('button', { name: 'Done' }).click();
  await expect(services.getByRole('row', { name: 'pipeline' })).toBeVisible();

  // In a small window the page scrolls; the tables on it are not squeezed and cut.
  for (const name of ['Nightly backup', 'Release notes', 'Load tests']) {
    await bridge.call('remote.addService', { server, name, role: 'developer' });
  }
  await section(page, 'Overview');
  await section(page, 'Service accounts');
  // The account opened before is still open.
  await expect(account.getByRole('button', { name: '1 key', expanded: true })).toBeVisible();
  await page.setViewportSize({ width: 880, height: 560 });
  await expect(services.getByRole('row', { name: 'pipeline' })).toBeAttached();
  const cut = await services.getByRole('table').evaluateAll((tables) =>
    tables.map((table) => {
      const box = table.parentElement as HTMLElement;
      return box.scrollHeight - box.clientHeight;
    }),
  );
  expect(cut).toEqual([0, 0]);
  await page.setViewportSize({ width: 1440, height: 900 });

  const address = /at=([^&]+)/.exec(team.invite)?.[1] ?? '';
  const outside = await playwright.request.newContext({
    baseURL: decodeURIComponent(address),
    ignoreHTTPSErrors: true,
    extraHTTPHeaders: { authorization: `Bearer ${token}` },
  });
  expect((await outside.get('/api/v1/me')).status()).toBe(200);
  await account.getByRole('button', { name: 'Actions for CI đơn hàng 🚀' }).click();
  await page.getByRole('menuitem', { name: 'Turn off' }).click();
  await expect(account).toContainText('Turned off');
  expect((await outside.get('/api/v1/me')).status()).toBe(401);
  await outside.dispose();

  // Someone who only develops is offered none of this, and the server refuses them as well.
  const added = await bridge.call('remote.addMember', {
    server,
    login: 'linh',
    name: 'Linh',
    role: 'developer',
  });
  const found = await second.call('remote.peek', { text: team.invite });
  const chosen = 'linh keeps a long passphrase';
  await second.call('remote.choosePassword', {
    server: found.server,
    address: found.address,
    pin: found.pin,
    login: 'linh',
    code: added.code,
    password: chosen,
  });
  await signIn(second, team, 'linh', chosen);
  await expect(second.call('remote.services', { server })).rejects.toThrow();
  await expect(second.call('remote.audit', { server })).rejects.toThrow();
  await expect(second.call('remote.keys', { server, team: true })).rejects.toThrow();
  await expect(second.call('remote.members', { server })).rejects.toThrow();
});

test('nothing moves away from the pointer while pages and answers come in', async ({
  bridge,
  page,
  workspace: _,
  openApp,
  team,
}) => {
  test.setTimeout(90_000);
  const server = await signIn(bridge, team, team.login, team.password);
  await bridge.call('remote.confirm', { server, password: team.password });
  await bridge.call('remote.newKey', { server, name: 'nightly', limits: {}, days: 3 });
  await keepCopies(page);
  await openApp();
  await run(page, 'Manage server');
  const nav = page.getByRole('navigation', { name: 'Server sections' });
  const placeOf = (what: Locator) => what.evaluate((one) => one.getBoundingClientRect().y);
  const last = nav.getByRole('button', { name: 'Audit log' });
  await expect(last).toBeVisible();
  const before = await placeOf(last);
  for (const name of ['Members', 'API keys', 'Team keys', 'Audit log', 'Overview']) {
    await section(page, name);
    expect(await placeOf(last), name).toBe(before);
  }

  const members = await section(page, 'Members');
  await members.getByRole('button', { name: 'Add member…' }).click();
  const form = page.getByRole('dialog', { name: 'Add member' });
  await form.getByRole('textbox', { name: 'Username' }).fill(team.login);
  const add = form.getByRole('button', { name: 'Add member' });
  const buttonBefore = await placeOf(add);
  await page.keyboard.press('Enter');
  await expect(form.getByRole('alert')).toBeVisible();
  expect(await placeOf(add)).toBe(buttonBefore);

  // One box opened another; closing the last leads the keyboard back to what opened the first.
  await form.getByRole('textbox', { name: 'Username' }).fill('linh');
  await page.keyboard.press('Enter');
  const invitation = page.getByRole('dialog', { name: 'Send this to linh' });
  await invitation.getByRole('button', { name: 'Copy message' }).click();
  await expect(page.getByText('Copied')).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(members.getByRole('button', { name: 'Add member…' })).toBeFocused();
  await expect(members.getByRole('row', { name: 'linh' })).toContainText('Invited');

  // In a narrow tab the pages are in a row, and a menu holds the ones past its end.
  await page.setViewportSize({ width: 640, height: 620 });
  await nav.getByRole('button', { name: 'More sections' }).click();
  await page.getByRole('menuitem', { name: 'Audit log' }).click();
  await expect(page.getByRole('region', { name: 'Audit log' })).toBeVisible();
  await expect(last).toBeInViewport({ ratio: 1 });
});

test('a machine signed out from another one says so', async ({
  bridge,
  page,
  workspace,
  openApp,
  team,
  second,
}) => {
  test.setTimeout(90_000);
  const server = await signIn(bridge, team, team.login, team.password);
  await bridge.call('sync.connect', { server }, workspace.id);
  await openApp();
  const bar = page.getByRole('contentinfo');
  await expect(bar).toContainText('Synced');
  // The server tab is a step away from what the status bar says about sync.
  await bar.getByRole('button', { name: /Synced/ }).click();
  await page.getByRole('button', { name: 'More sync actions' }).click();
  await page.getByRole('menuitem', { name: 'Manage server' }).click();
  await expect(page.getByRole('navigation', { name: 'Server sections' })).toBeVisible();
  await signIn(second, team, team.login, team.password);
  await second.call('remote.endOtherSessions', { server });
  await expect(bar).toContainText('Signed out', { timeout: 40_000 });
});

test('a lost device is signed out from the list of devices', async ({
  bridge,
  page,
  workspace: _,
  openApp,
  team,
  second,
}) => {
  test.setTimeout(90_000);
  await signIn(bridge, team, team.login, team.password);
  const server = await signIn(second, team, team.login, team.password);
  await openApp();
  await run(page, 'Manage server');
  const devices = await section(page, 'Devices');
  const rows = devices.getByRole('row').filter({ hasText: 'App' });
  await expect(rows).toHaveCount(2);
  const other = rows.filter({ hasNotText: 'This device' });
  await other.getByRole('button', { name: 'Sign out' }).click();
  await expect(rows).toHaveCount(1);
  await expect(second.call('remote.account', { server })).rejects.toThrow();
});

test('a key works until it is revoked, and the log shows who did what', async ({
  bridge,
  page,
  workspace,
  openApp,
  team,
  playwright,
}) => {
  test.setTimeout(90_000);
  await signIn(bridge, team, team.login, team.password);
  await keepCopies(page);
  await openApp();
  await run(page, 'Manage server');

  const keys = await section(page, 'API keys');
  await keys.getByRole('button', { name: 'New key…' }).click();
  const form = page.getByRole('dialog', { name: 'New API key' });
  await form.getByRole('textbox', { name: 'Key name' }).fill('CI đơn hàng, bản "mới" 🚀');
  await form.getByRole('button', { name: 'Create key' }).click();
  await confirmPassword(page, team.password);
  const shown = page.getByRole('dialog', { name: /^Copy the key/ });
  const token = (await shown.getByText(/^s1k_/).textContent()) ?? '';
  // Closing without copying would lose it for good, so the app asks first.
  await shown.getByRole('button', { name: 'Done' }).click();
  const lose = page.getByRole('dialog', { name: 'Close without copying?' });
  await lose.getByRole('button', { name: 'Cancel' }).click();
  await shown.getByRole('button', { name: 'Copy key' }).click();
  await shown.getByRole('button', { name: 'Done' }).click();
  await expect(shown).toBeHidden();
  await expect(page.getByText(token)).toHaveCount(0);

  const address = /at=([^&]+)/.exec(team.invite)?.[1] ?? '';
  const outside = await playwright.request.newContext({
    baseURL: decodeURIComponent(address),
    ignoreHTTPSErrors: true,
    extraHTTPHeaders: { authorization: `Bearer ${token}` },
  });
  expect((await outside.get('/api/v1/me')).status()).toBe(200);

  const teamKeys = await section(page, 'Team keys');
  await expect(teamKeys.getByRole('row', { name: /CI đơn hàng/ })).toContainText('127.0.0.1');
  await teamKeys.getByRole('button', { name: 'Revoke all…' }).click();
  const all = page.getByRole('dialog', { name: 'Revoke every key of the team?' });
  const confirm = all.getByRole('button', { name: 'Revoke all keys' });
  await all.getByLabel('Type revoke to confirm').fill('revok');
  await expect(confirm).toBeDisabled();
  await all.getByLabel('Type revoke to confirm').fill('revoke');
  await confirm.click();
  await expect(all).toBeHidden();
  await expect(teamKeys).toContainText('No API keys yet.');
  expect((await outside.get('/api/v1/me')).status()).toBe(401);
  await outside.dispose();

  const log = await section(page, 'Audit log');
  await expect(log.getByRole('button', { name: /Revoked an API key/ }).first()).toBeVisible();
  await log.getByRole('button', { name: 'Export' }).click();
  await page.getByRole('menuitem', { name: 'Export as CSV…' }).click();
  const path = join(workspace.path, '..', 'audit.csv');
  const ask = page.getByRole('dialog', { name: 'Export the audit log' });
  await ask.getByRole('textbox').fill(path);
  await page.keyboard.press('Enter');
  const toast = page.getByText(/^Exported \d+ rows?$/);
  await expect(toast).toBeVisible();
  const rows = Number(/\d+/.exec((await toast.textContent()) ?? '')?.[0]);
  const csv = await readFile(path, 'utf8');
  // A header and one line each; the key's name, inside the JSON of the last column, keeps its comma
  // and quotes through both kinds of escaping.
  expect(csv.trimEnd().split('\n')).toHaveLength(rows + 1);
  expect(csv).toContain(String.raw`CI đơn hàng, bản \""mới\"" 🚀`);
  expect(csv).not.toContain(token);
});

test('a long list of keys draws only the rows on screen and still reaches the last one', async ({
  bridge,
  page,
  workspace: _,
  openApp,
  team,
}) => {
  test.setTimeout(90_000);
  const server = await signIn(bridge, team, team.login, team.password);
  await bridge.call('remote.confirm', { server, password: team.password });
  const count = 130;
  for (let at = 0; at < count; at++) {
    const key = { server, name: `Khoá ${at}`, limits: {}, days: 30 };
    // The server slows down whoever asks this fast.
    await expect(() => bridge.call('remote.newKey', key)).toPass();
  }
  // By now the server may refuse the very next call, and the page would show that instead of the
  // keys. It lets 20 more through each second.
  await page.waitForTimeout(2_000);
  await openApp();
  await run(page, 'Manage server');
  const keys = await section(page, 'Team keys');
  const rows = keys.getByRole('row', { name: /^Khoá/ });
  await expect(keys.getByRole('table')).toHaveAttribute('aria-rowcount', String(count + 1));
  expect(await rows.count()).toBeLessThan(60);
  // Newest first, so the first one made is at the very end.
  await rows.first().hover();
  await page.mouse.wheel(0, 100_000);
  const last = keys.getByRole('row', { name: 'Khoá 0', exact: true });
  await expect(last).toBeInViewport();
  await last.getByRole('checkbox').check();
  await page.mouse.wheel(0, -100_000);
  await expect(rows.first()).toBeInViewport();
  await expect(last).toBeHidden();
  await expect(keys.getByRole('button', { name: 'Revoke selected (1)…' })).toBeEnabled();
});

/** What an authenticator app holding `secret` shows at `at` (RFC 6238). */
function codeAt(secret: string, at: number): string {
  const letters = 'ABCDEFGHIJKLMNOPQRSTUVWXYZ234567';
  const bits = [...secret].map((one) => letters.indexOf(one).toString(2).padStart(5, '0')).join('');
  const key = Buffer.from((bits.match(/.{8}/g) ?? []).map((byte) => Number.parseInt(byte, 2)));
  const step = Buffer.alloc(8);
  step.writeBigUInt64BE(BigInt(Math.floor(at / 30_000)));
  const mac = createHmac('sha1', key).update(step).digest();
  const offset = (mac.at(-1) ?? 0) & 0x0f;
  return String((mac.readUInt32BE(offset) & 0x7fffffff) % 1_000_000).padStart(6, '0');
}

test('two-factor sign-in is turned on by scanning, then asked for, and a recovery code works once', async ({
  bridge,
  page,
  workspace: _,
  openApp,
  team,
}) => {
  test.setTimeout(90_000);
  const server = await signIn(bridge, team, team.login, team.password);
  await openApp();
  await run(page, 'Manage server');
  const account = await section(page, 'My account');
  await account.getByRole('button', { name: 'Turn on two-factor sign-in…' }).click();
  await confirmPassword(page, team.password);
  const enable = page.getByRole('dialog', { name: 'Turn on two-factor sign-in' });
  await expect(
    enable.getByRole('img', { name: 'QR code for your authenticator app' }),
  ).toBeVisible();
  const secret = (await enable.getByText(/^[A-Z2-7]{32}$/).textContent()) ?? '';
  await enable.getByRole('textbox', { name: 'Six-digit code' }).fill(codeAt(secret, Date.now()));
  await enable.getByRole('button', { name: 'Turn on' }).click();

  const kept = page.getByRole('dialog', { name: 'Keep your recovery codes' });
  const codes = await kept.getByRole('listitem').allTextContents();
  expect(codes).toHaveLength(10);
  // Closing before saying they are saved would lose them, so the app asks first.
  await expect(kept.getByRole('button', { name: 'Done' })).toBeDisabled();
  await page.keyboard.press('Escape');
  const lose = page.getByRole('dialog', { name: 'Close without copying?' });
  await lose.getByRole('button', { name: 'Cancel' }).click();
  await kept.getByRole('checkbox', { name: 'I saved these codes' }).check();
  await kept.getByRole('button', { name: 'Done' }).click();
  await expect(account).toContainText('Recovery codes left10');

  const signInAgain = async (code: string) => {
    await page.getByRole('tab', { name: /127\.0\.0\.1/ }).click();
    await bridge.call('remote.signOut', { server });
    await page.getByRole('button', { name: 'Open server settings' }).click();
    await page.getByRole('button', { name: 'Sign in', exact: true }).click();
    const dialog = page.getByRole('dialog', { name: 'Sign in to the server' });
    await dialog.getByRole('textbox', { name: 'Username' }).fill(team.login);
    await dialog.getByLabel('Password').fill(team.password);
    await dialog.getByRole('button', { name: 'Sign in' }).click();
    await dialog.getByRole('textbox', { name: 'Two-factor code' }).fill(code);
    await dialog.getByRole('button', { name: 'Sign in' }).click();
    return dialog;
  };
  await expect(await signInAgain(codes[0] ?? '')).toBeHidden();
  const used = await signInAgain(codes[0] ?? '');
  await expect(used).toContainText('That code is wrong or already used.');
  // The authenticator's next code gets in too.
  await used
    .getByRole('textbox', { name: 'Two-factor code' })
    .fill(codeAt(secret, Date.now() + 30_000));
  await used.getByRole('button', { name: 'Sign in' }).click();
  await expect(used).toBeHidden();
});
