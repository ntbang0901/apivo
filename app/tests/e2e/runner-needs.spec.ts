import { execFile } from 'node:child_process';
import { readdir, readFile } from 'node:fs/promises';
import { dirname, join } from 'node:path';
import { promisify } from 'node:util';
import type { Page } from '@playwright/test';
import { blankConfig } from '../../src/features/runner/config';
import { blankCollection, blankEnvironment, blankField, blankRequest } from '../../src/state/blank';
import { expect, type TestWorkspace, test } from './app';
import type { Bridge } from './bridge';
import { startSelfSigned } from './secure';

/** What one run needs from the user: questions, vault, production environment. */

const VALUE = 'gia-tri/rat+bi mat=2026';
const PASSWORD = 'mat khau dai';
const program = join(
  dirname(process.env.S1POST_BRIDGE_BIN ?? join(import.meta.dirname, '../../../target/debug/x')),
  's1post',
);

const button = (page: Page, name: string | RegExp) =>
  page.getByRole('button', { name, exact: typeof name === 'string' }).filter({ visible: true });
const results = (page: Page) => page.getByRole('listbox', { name: 'Results by request' });
const detail = (page: Page) => page.getByRole('region', { name: 'Details of the selected row' });
const dialog = (page: Page, name: string) => page.getByRole('dialog', { name });
const ended = (page: Page) => expect(button(page, 'Rerun')).toBeVisible({ timeout: 30_000 });

type Parts = Parameters<typeof blankRequest>[0];

const collection = ({ add }: TestWorkspace, name: string) =>
  add({ kind: 'collection', ...blankCollection(name) });
const put = ({ add }: TestWorkspace, parent: string, request: Parts) =>
  add({ kind: 'request', ...blankRequest(request) }, { parent });

const prepare = (
  { call }: TestWorkspace,
  id: string,
  change: Parameters<typeof blankConfig>[0] = {},
) =>
  call('state.set', {
    key: `run ${id}`,
    value: { targets: [id], config: blankConfig(change), shown: null, view: 'setup' },
    app: false,
  });

async function openSetup(page: Page, name: string): Promise<void> {
  await page.getByRole('treeitem', { name, exact: true }).click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Run…' }).click();
  await expect(page.getByRole('region', { name: 'Requests to run' })).toBeVisible();
}

/** A vault with a password, locked, as after restarting the machine. */
async function lockedVault(bridge: Bridge, domains: string[] = []): Promise<void> {
  await bridge.call('vault.add', { name: 'Khóa', value: VALUE, domains });
  await bridge.call('vault.setPassword', { password: PASSWORD });
  await bridge.call('vault.lock');
}

async function unlock(page: Page): Promise<void> {
  const ask = dialog(page, 'Unlock the vault');
  await ask.getByLabel('Vault password').fill(PASSWORD);
  await page.keyboard.press('Enter');
  await expect(ask).toHaveCount(0);
}

const sentValue = (header: unknown) => Buffer.from(String(header), 'latin1').toString();

async function filesContaining(folder: string, text: string): Promise<string[]> {
  const entries = await readdir(folder, { recursive: true, withFileTypes: true });
  const found: string[] = [];
  for (const entry of entries.filter((one) => one.isFile())) {
    const path = join(entry.parentPath, entry.name);
    if ((await readFile(path)).includes(text)) found.push(path);
  }
  return found;
}

test('three iterations two threads: the question and the vault are each asked once, and rerunning prefills the old answer', async ({
  openApp,
  workspace,
  bridge,
  server,
}) => {
  await lockedVault(bridge);
  const shop = await collection(workspace, 'Kho');
  const fails = "pm.test('vòng giữa hỏng', () => pm.expect(pm.info.iteration).to.not.eql(1));";
  await put(workspace, shop, {
    name: 'Đặt',
    url: `${server.url}/books`,
    headers: [
      blankField({ name: 'X-Ma', value: '{{?Mã OTP}}' }),
      blankField({ name: 'X-Khoa', value: '{{vault:Khóa}}' }),
    ],
    scripts: { beforeRequest: '', afterResponse: fails },
  });
  await prepare(workspace, shop, { iterations: 3, threads: 2 });
  const page = await openApp();
  await openSetup(page, 'Kho');

  await button(page, 'Run 1 request').click();
  const ask = dialog(page, 'Fill in before running');
  await ask.getByRole('textbox', { name: 'Mã OTP' }).fill('482913');
  expect(server.received).toHaveLength(0);
  await ask.getByRole('button', { name: 'Run' }).click();
  await unlock(page);
  await ended(page);
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await expect(page.getByText('3/3 request')).toBeVisible();
  expect(server.received.map(({ headers }) => headers['x-ma'])).toEqual(Array(3).fill('482913'));
  expect(server.received.map(({ headers }) => sentValue(headers['x-khoa']))).toEqual(
    Array(3).fill(VALUE),
  );

  await button(page, 'Rerun 1 failed').click();
  await expect(ask.getByRole('textbox', { name: 'Mã OTP' })).toHaveValue('482913');
  await ask.getByRole('button', { name: 'Run' }).click();
  await expect(page.getByText('1/1 request')).toBeVisible();
  await expect(page.getByRole('dialog')).toHaveCount(0);
  expect(server.received).toHaveLength(4);

  await page.keyboard.press('F8');
  for (const tab of await detail(page).getByRole('tab').all()) {
    await tab.click();
    expect(await page.content()).not.toContain(VALUE);
  }
  await detail(page).getByRole('tab', { name: 'Network' }).click();

  const [latest] = await workspace.call('run.list');
  if (!latest) throw new Error('chưa có lần chạy nào');
  for (const format of ['json', 'junit', 'html'] as const) {
    const path = join(workspace.path, `ket-qua.${format}`);
    await workspace.call('run.export', { run: latest.id, format, path });
  }
  // The OTP code is not a masked field, so it rightly appears in the sent request. Vault values do not.
  expect(await filesContaining(bridge.folder, VALUE)).toEqual([]);
});

test('a sign-in request in another collection with a question: three iterations ask exactly once, when needed', async ({
  openApp,
  workspace,
  server,
}) => {
  server.files.set('/dang-nhap', '{"token":"tk-1"}');
  const accounts = await collection(workspace, 'Accounts');
  const login = await put(workspace, accounts, {
    name: 'Đăng nhập',
    url: `${server.url}/dang-nhap`,
    headers: [blankField({ name: 'X-Otp', value: '{{?Mã OTP}}' })],
  });
  const shop = await collection(workspace, 'Kho');
  await put(workspace, shop, {
    name: 'Xem',
    url: `${server.url}/books`,
    auth: { type: 'loginRequest', request: login, path: '$.token' },
  });
  await prepare(workspace, shop, { iterations: 3 });
  const page = await openApp();
  await openSetup(page, 'Kho');

  await button(page, 'Run 1 request').click();
  const ask = dialog(page, 'Fill in for “Đăng nhập”');
  await ask.getByRole('textbox', { name: 'Mã OTP' }).fill('112233');
  expect(server.received).toHaveLength(0);
  await ask.getByRole('button', { name: 'Send' }).click();
  await ended(page);
  await expect(page.getByText('3/3 request')).toBeVisible();
  await expect(page.getByRole('dialog')).toHaveCount(0);
  const logins = server.received.filter(({ path }) => path === '/dang-nhap');
  expect(logins.map(({ headers }) => headers['x-otp'])).toEqual(['112233']);
  const sent = server.received.filter(({ path }) => path === '/books');
  expect(sent.map(({ headers }) => headers.authorization)).toEqual(Array(3).fill('Bearer tk-1'));
});

test('production environment: declining the confirmation sends the server nothing', async ({
  openApp,
  workspace,
  server,
}) => {
  const live = await workspace.add({
    kind: 'environment',
    ...blankEnvironment('Thật'),
    careful: true,
  });
  const shop = await collection(workspace, 'Kho');
  await put(workspace, shop, { name: 'Xem', url: `${server.url}/books?ma={{?Mã}}` });
  await prepare(workspace, shop, { environment: live, iterations: 2 });
  const page = await openApp();
  await openSetup(page, 'Kho');

  await button(page, 'Run 1 request').click();
  const ask = dialog(page, 'Run in Thật?');
  await expect(ask).toContainText('About to send 2 requests, iterations: 2.');
  await expect(ask.getByRole('textbox', { name: 'Mã' })).toBeFocused();
  await page.keyboard.press('Escape');
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await page.waitForTimeout(300);
  expect(server.received).toHaveLength(0);
  expect(await workspace.call('run.list')).toHaveLength(0);
});

test('the vault blocks an unlisted host: allow right on the error row and it passes', async ({
  openApp,
  workspace,
  bridge,
  server,
}) => {
  await bridge.call('vault.add', { name: 'Khóa', value: VALUE, domains: ['api.example.com'] });
  const shop = await collection(workspace, 'Kho');
  await put(workspace, shop, {
    name: 'Xem',
    url: `${server.url}/books`,
    headers: [blankField({ name: 'X-Khoa', value: '{{vault:Khóa}}' })],
    scripts: {
      beforeRequest: '',
      afterResponse: "pm.test('Trả về 200', () => pm.response.to.have.status(200));",
    },
  });
  await prepare(workspace, shop);
  const page = await openApp();
  await openSetup(page, 'Kho');
  await button(page, 'Run 1 request').click();
  await ended(page);
  expect(server.received).toHaveLength(0);

  await results(page).getByRole('option').first().click();
  // Assertions still run although the request did not go, so it has to say why they failed.
  await expect(detail(page)).toContainText('any test that needs a response failed with it');
  const { host } = new URL(server.url);
  await expect(detail(page).getByRole('button', { name: 'Open in the vault' })).toBeVisible();
  await detail(page)
    .getByRole('button', { name: `Allow ${host} and rerun this row` })
    .click();
  await expect(results(page).getByRole('option', { name: /^Đạt|200/ })).toBeVisible();
  expect(sentValue(server.received.at(-1)?.headers['x-khoa'])).toBe(VALUE);
  const [item] = await bridge.call('vault.list');
  expect(item?.domains).toEqual(['api.example.com', host]);
});

test('a script meets a locked vault: set the question aside with Escape; without unlocking the row offers to unlock and rerun', async ({
  openApp,
  workspace,
  bridge,
  server,
}) => {
  await lockedVault(bridge);
  const shop = await collection(workspace, 'Kho');
  const code = "pm.test('có khóa', async () => pm.expect(await pm.vault.get('Khóa')).to.be.ok);";
  await put(workspace, shop, {
    name: 'Xem',
    url: `${server.url}/books`,
    scripts: { beforeRequest: '', afterResponse: code },
  });
  await prepare(workspace, shop);
  const page = await openApp();
  await openSetup(page, 'Kho');
  await button(page, 'Run 1 request').click();
  await button(page, 'Always allow for this collection').click();
  const ask = dialog(page, 'Unlock the vault');
  await expect(ask).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(ask).toHaveCount(0);
  await expect(page.getByText('Waiting for you to unlock the vault')).toBeVisible();
  await page.keyboard.press('Meta+k');
  await page.keyboard.type('Answer the waiting run');
  await page.keyboard.press('Enter');
  await ask.getByRole('button', { name: 'Cancel', exact: true }).click();
  await ended(page);

  await page.keyboard.press('F8');
  await expect(detail(page)).toContainText('the script could not get the value it needs');
  await detail(page).getByRole('button', { name: 'Unlock the vault and rerun this row' }).click();
  await unlock(page);
  await expect(results(page).getByRole('option', { name: /^Passed/ })).toBeVisible();
  await expect(page.getByRole('dialog')).toHaveCount(0);
  expect(await page.content()).not.toContain(VALUE);
});

test('the CI command runs with the real s1post and exactly the environment variables it lists', async ({
  openApp,
  workspace,
  bridge,
  server,
}) => {
  await lockedVault(bridge);
  const shop = await collection(workspace, 'Kho');
  await put(workspace, shop, {
    name: 'Đặt',
    url: `${server.url}/books`,
    headers: [
      blankField({ name: 'X-Ma', value: '{{?Mã OTP}}' }),
      blankField({ name: 'X-Khoa', value: '{{vault:Khóa}}' }),
      blankField({ name: 'X-La', value: "{{?--user's}}" }),
    ],
    scripts: {
      beforeRequest: '',
      afterResponse: "pm.test('két', async () => pm.expect(await pm.vault.get('Khóa')).to.be.ok);",
    },
  });
  await prepare(workspace, shop);
  const page = await openApp();
  await openSetup(page, 'Kho');
  await button(page, 'Command for CI').click();
  const shown = dialog(page, 'Command for CI');
  const command = (await shown.locator('pre').textContent()) ?? '';
  await expect(shown).toContainText('M__OTP (Mã OTP)');
  await expect(shown).toContainText('The machine needs a vault with these items: Khóa.');
  await expect(shown).toContainText('--allow-vault-scripts');
  expect(command).not.toContain(VALUE);

  const run = (answers: Record<string, string>) =>
    promisify(execFile)('/bin/sh', ['-c', `s1post() { "${program}" "$@"; }; ${command}`], {
      cwd: workspace.path,
      env: {
        PATH: process.env.PATH,
        HOME: join(bridge.folder, 'nha'),
        S1POST_DATA: join(bridge.folder, 'data'),
        S1POST_VAULT_PASSWORD: PASSWORD,
        ...answers,
      },
    });
  await expect(run({ M__OTP: '775533' })).rejects.toThrow('__USER_S');
  expect(server.received).toHaveLength(0);
  const { stdout } = await run({ M__OTP: '775533', __USER_S: 'a=b "c" $d' });
  expect(stdout).not.toContain(VALUE);
  const [got] = server.received;
  expect(got?.headers['x-ma']).toBe('775533');
  expect(got?.headers['x-la']).toBe('a=b "c" $d');
  expect(sentValue(got?.headers['x-khoa'])).toBe(VALUE);
});

test('a broken script shows its error as soon as the row opens', async ({
  openApp,
  workspace,
  server,
}) => {
  const shop = await collection(workspace, 'Kho');
  await put(workspace, shop, {
    name: 'Xem',
    url: `${server.url}/books`,
    scripts: { beforeRequest: 'throw new Error("chưa có mã đơn")', afterResponse: '' },
  });
  await prepare(workspace, shop);
  const page = await openApp();
  await openSetup(page, 'Kho');
  await button(page, 'Run 1 request').click();
  await ended(page);
  await page.keyboard.press('F8');
  await expect(detail(page)).toContainText('chưa có mã đơn');
});

test("the server's expiring certificate is on the summary page", async ({
  openApp,
  workspace,
  bridge,
}) => {
  const secure = await startSelfSigned(bridge.folder);
  try {
    const shop = await collection(workspace, 'Kho');
    await put(workspace, shop, { name: 'Xem', url: secure.url });
    const settings = await workspace.call('settings.get');
    const send = { ...settings.send, verifyTls: false };
    await workspace.call('settings.set', { settings: { ...settings, send } });
    await prepare(workspace, shop);
    const page = await openApp();
    await openSetup(page, 'Kho');
    await button(page, 'Run 1 request').click();
    await ended(page);
    const summary = page.getByRole('region', { name: 'Summary' });
    await expect(summary.getByText('Server certificates')).toBeVisible();
    await expect(summary).toContainText('127.0.0.1');
    await expect(summary).toContainText('expires on');
  } finally {
    secure.stop();
  }
});
