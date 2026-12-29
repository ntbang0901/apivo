import { execFile } from 'node:child_process';
import { mkdir, readdir, readFile, rm, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import { promisify } from 'node:util';
import type { Page } from '@playwright/test';
import type { Config } from '../../src/engine/api';
import { blankCollection, blankField, blankRequest } from '../../src/state/blank';
import { test as base, expect, type TestWorkspace } from './app';
import { commandLine, startBridge } from './bridge';
import {
  AWS_SECRET,
  type FakeVault,
  startAws,
  startTarget,
  startVault,
  TOKEN,
  writeOp,
} from './keystores';

const test = base.extend<{ vault: FakeVault }>({
  bridge: async ({ firstRun }, use) => {
    // `sh` reads `.profile` of the fake home, so the fake `op` command is found like the real one.
    const before = process.env.SHELL;
    process.env.SHELL = '/bin/sh';
    process.env.S1POST_KEYSTORE_STALE_MS = '0';
    const bridge = await startBridge(undefined, { firstRun });
    process.env.SHELL = before;
    delete process.env.S1POST_KEYSTORE_STALE_MS;
    await use(bridge);
    await bridge.stop();
  },
  // biome-ignore lint/correctness/noEmptyPattern: Playwright requires the first parameter to be an object
  vault: async ({}, use) => {
    const vault = await startVault();
    await use(vault);
    await vault.stop();
  },
});

const FIRST = 'mat-khau-thu-nhat/A+1';
const SECOND = 'mat-khau-thu-hai-B2';
const THIRD = 'mat-khau-thu-ba-C3';
/** Another field of the same secret: the app does not know to mask it. */
const OTHER = 'truong-khac-khong-duoc-ghi';

const visible = (page: Page, role: 'button' | 'combobox' | 'textbox', name: string) =>
  page.getByRole(role, { name, exact: true }).filter({ visible: true });
const status = (page: Page, text: string) =>
  page.getByText(text, { exact: true }).filter({ visible: true });
const send = (page: Page) => visible(page, 'button', 'Send').click();
const openVaultTab = (page: Page) =>
  page.getByRole('contentinfo').getByRole('button', { name: 'Vault', exact: true }).click();
const section = (page: Page, name: string) =>
  page.getByRole('radio', { name, exact: true }).filter({ visible: true }).click();
const requestTab = (page: Page) =>
  page.getByRole('tablist', { name: 'Tabs' }).getByRole('tab', { name: /Tạo đơn/ });

async function addRequest(workspace: TestWorkspace, url: string, count = 1) {
  const parent = await workspace.add({ kind: 'collection', ...blankCollection('Thanh toán') });
  const headers = [blankField({ name: 'X-Khoa', value: '{{vault:Khóa prod}}' })];
  for (let at = 0; at < count; at++) {
    const name = at ? `Đơn ${at}` : 'Tạo đơn';
    const request = blankRequest({ name, url, headers });
    await workspace.add({ kind: 'request', ...request }, { parent });
  }
  return parent;
}

async function openRequest(page: Page) {
  await page.getByRole('treeitem', { name: /Thanh toán/ }).click();
  await page.getByRole('treeitem', { name: /Tạo đơn/ }).dblclick();
  await expect(visible(page, 'textbox', 'Request name')).toHaveValue('Tạo đơn');
}

/** Connections and linked items built through the very calls the interface uses. */
async function connect(
  workspace: TestWorkspace,
  config: Config,
  place: string,
  credentials: Record<string, string> = {},
) {
  const { id } = await workspace.call('keystore.add', {
    name: 'Kho công ty',
    config,
    credentials,
  });
  await workspace.call('vault.link', { name: 'Khóa prod', store: id, place });
  return id;
}

const hashiCorp = (vault: FakeVault, auth: Record<string, unknown>): Config =>
  ({
    kind: 'hashiCorp',
    address: vault.url,
    namespace: '',
    skipVerify: false,
    auth,
  }) as Config;

/** Which files in the folder still reveal one of these words. */
async function filesWith(folder: string, words: string[]): Promise<string[]> {
  const entries = await readdir(folder, { recursive: true, withFileTypes: true });
  const paths = entries.filter((one) => one.isFile()).map((one) => join(one.parentPath, one.name));
  const found = await Promise.all(
    paths.map(async (path) => {
      const content = await readFile(path).catch(() => Buffer.alloc(0));
      const forms = words.flatMap((word) => [word, Buffer.from(word).toString('base64')]);
      return forms.some((form) => content.includes(form)) ? path : '';
    }),
  );
  return found.filter(Boolean);
}

async function runAll(workspace: TestWorkspace, collection: string) {
  await workspace.call('run.start', { targets: [collection], config: { threads: 4 } as never });
  await expect
    .poll(async () => (await workspace.call('run.list'))[0]?.state, { timeout: 20_000 })
    .not.toBe('running');
}

test('connect Vault with a token, send the new value after a change, and leave it nowhere', async ({
  openApp,
  workspace,
  vault,
  bridge,
}) => {
  vault.secrets.set('app/prod', { password: FIRST, note: OTHER });
  let wanted = FIRST;
  const target = await startTarget(() => wanted);
  await addRequest(workspace, `${target.url}/don`);
  const page = await openApp();

  await openVaultTab(page);
  await section(page, 'External stores');
  await page.getByRole('button', { name: 'Connect a store' }).first().click();
  await page.getByRole('button', { name: /HashiCorp Vault/ }).click();
  const form = page.getByRole('dialog', { name: 'Connect HashiCorp Vault' });
  await expect(form.getByRole('textbox', { name: 'Store name' })).toHaveValue('Vault');
  await form.getByRole('textbox', { name: 'URL' }).fill(vault.url);
  await form.getByRole('combobox', { name: 'Sign-in method' }).click();
  await page.getByRole('option', { name: 'Paste a token' }).click();
  await form.getByLabel('Token', { exact: true }).fill(TOKEN);
  await form.getByRole('button', { name: 'Connect', exact: true }).click();
  await expect(page.getByText('Store “Vault” is ready')).toBeVisible();
  const row = page.getByRole('listitem').filter({ hasText: 'No item uses it yet' });
  await expect(row).toContainText('Ready');

  await section(page, 'Items');
  await page.getByRole('button', { name: 'Add to the vault' }).last().click();
  const item = page.getByRole('dialog', { name: 'Add to the vault' });
  await item.getByRole('textbox', { name: 'Name' }).fill('Khóa prod');
  await item.getByRole('radio', { name: 'External store' }).click();
  await item.getByRole('combobox', { name: 'Connection' }).click();
  await page.getByRole('option', { name: /Vault/ }).click();
  await item
    .getByRole('textbox', { name: 'Location in the store' })
    .fill('secret/app/prod#password');
  await item.getByRole('button', { name: 'Try fetching' }).click();
  await expect(item.getByRole('status')).toHaveText(`Fetched, ${FIRST.length} characters`);
  await expect(item.getByRole('textbox', { name: 'Location in the store' })).toHaveValue(
    'kv2:secret:app/prod#password',
  );
  await expect(item).not.toContainText(FIRST);
  await item.getByRole('button', { name: 'Add', exact: true }).click();
  const linked = page.getByRole('row', { name: /Khóa prod/ });
  await expect(linked).toContainText('secret/app/prod#password');
  await expect(linked).toContainText('Vault');

  await openRequest(page);
  await send(page);
  await expect(status(page, '200 OK')).toBeVisible();

  vault.secrets.set('app/prod', { password: SECOND, note: OTHER });
  wanted = SECOND;
  await openVaultTab(page);
  await section(page, 'External stores');
  await page.getByRole('button', { name: 'More actions for Vault' }).click();
  await page.getByRole('menuitem', { name: 'Fetch a fresh value' }).click();
  await requestTab(page).click();
  await send(page);
  await expect.poll(() => target.received.length).toBe(2);
  await expect(status(page, '200 OK')).toBeVisible();
  expect(target.received[1]?.headers['x-khoa']).toBe(SECOND);

  vault.secrets.set('app/prod', { password: THIRD, note: OTHER });
  wanted = THIRD;
  await send(page);
  await expect(status(page, '401 Unauthorized')).toBeVisible();
  await expect(
    page.getByText(/“Khóa prod” was fetched from the store \d+ minutes? ago/),
  ).toBeVisible();
  expect(target.received).toHaveLength(3);
  await page.getByRole('button', { name: 'Fetch a fresh value and send again' }).click();
  await expect(status(page, '200 OK')).toBeVisible();

  await page
    .getByRole('contentinfo')
    .getByRole('button', { name: /Console/ })
    .click();
  const log = page.getByRole('log', { name: 'Console' });
  await expect(log.getByText('GET secret/data/app/prod').first()).toBeVisible();
  const secrets = [FIRST, SECOND, THIRD, OTHER, TOKEN];
  for (const secret of secrets) await expect(log).not.toContainText(secret);
  const kept = JSON.stringify([
    await workspace.call('history.list', {}),
    await workspace.call('console.list'),
    await workspace.call('vault.list'),
  ]);
  for (const secret of secrets) expect(kept).not.toContain(secret);
  expect(await filesWith(bridge.folder, secrets)).toEqual([]);
  await target.stop();
});

test('not signed in, it asks right at send, and signing in lets the request go', async ({
  openApp,
  workspace,
  vault,
  server,
}) => {
  vault.secrets.set('app/prod', { password: FIRST });
  await addRequest(workspace, `${server.url}/echo`);
  const auth = {
    method: 'oidc',
    mount: '',
    role: '',
    redirect: 'http://127.0.0.1/oidc/callback',
  };
  await connect(workspace, hashiCorp(vault, auth), 'kv2:secret:app/prod#password');
  const page = await openApp();
  await openRequest(page);

  // Unheld, the sign-in finishes at once and the dialog can close before it is ever seen.
  const finishLogin = vault.holdLogin();
  const opened = page.context().waitForEvent('page');
  await send(page);
  const popup = await opened;
  await popup.waitForLoadState();
  const dialog = page.getByRole('dialog', { name: 'Sign in to “Kho công ty”' });
  await expect(dialog).toContainText('waiting for “Khóa prod”');
  finishLogin();
  await popup.reload();
  await popup.close();
  await expect(status(page, '200 OK')).toBeVisible();
  await expect(dialog).toHaveCount(0);
  expect(server.received.at(-1)?.headers['x-khoa']).toBe(FIRST);

  // Reload: the tab stays open and the sign-in session remains.
  await openApp();
  await expect(visible(page, 'textbox', 'Request name')).toHaveValue('Tạo đơn');
  await send(page);
  await expect.poll(() => server.received.length).toBe(2);
  await expect(page.getByRole('dialog')).toHaveCount(0);

  await openVaultTab(page);
  await section(page, 'External stores');
  await page.getByRole('button', { name: 'More actions for Kho công ty' }).click();
  await page.getByRole('menuitem', { name: 'Sign out' }).click();
  await expect(page.getByRole('listitem').filter({ hasText: 'Not signed in' })).toBeVisible();
  vault.holdLogin();
  await requestTab(page).click();
  await send(page);
  await dialog.getByRole('button', { name: 'Cancel', exact: true }).click();
  await expect(page.getByText(/not signed in to store "Kho công ty"/i).first()).toBeVisible();
  await expect(
    page.getByRole('button', { name: 'Sign in and send again' }).filter({ visible: true }),
  ).toBeVisible();
});

test('one run reads each secret once, and a dead store lets no request go', async ({
  workspace,
  vault,
  server,
}) => {
  vault.secrets.set('app/prod', { password: FIRST });
  const collection = await addRequest(workspace, `${server.url}/echo`, 50);
  const id = await connect(
    workspace,
    hashiCorp(vault, { method: 'token', fromFile: false }),
    'kv2:secret:app/prod#password',
    { token: TOKEN },
  );
  await runAll(workspace, collection);
  expect(server.received).toHaveLength(50);
  expect(vault.reads()).toBe(1);

  vault.seal();
  await workspace.call('keystore.forget', { id });
  await runAll(workspace, collection);
  expect(server.received).toHaveLength(50);
  expect(vault.reads()).toBe(2);
});

test('AWS with profile, MFA and role: asks the code once then fetches', async ({
  openApp,
  workspace,
  bridge,
  server,
}) => {
  const aws = await startAws({ user: 'an', password: FIRST });
  const folder = join(bridge.folder, 'nha', '.aws');
  await mkdir(folder, { recursive: true });
  await writeFile(
    join(folder, 'credentials'),
    `[cong-ty]\naws_access_key_id = AKTHU\naws_secret_access_key = ${AWS_SECRET}\n`,
  );
  await addRequest(workspace, `${server.url}/echo`);
  await connect(
    workspace,
    {
      kind: 'aws',
      region: 'ap-southeast-1',
      keys: { source: 'profile', profile: 'cong-ty' },
      mfaSerial: 'arn:aws:iam::123456789012:mfa/an',
      roleArn: 'arn:aws:iam::123456789012:role/doc',
      endpoint: aws.url,
    },
    'app/prod#password',
  );
  const page = await openApp();
  await openRequest(page);
  await send(page);
  const dialog = page.getByRole('dialog', { name: 'Sign in to “Kho công ty”' });
  const code = dialog.getByRole('textbox', { name: '6-digit code of the MFA device' });
  await code.fill('000000');
  await code.press('Enter');
  await expect(dialog.getByRole('alert')).toContainText('did not accept this MFA code');
  await code.fill('123456');
  await code.press('Enter');
  await expect(status(page, '200 OK')).toBeVisible();
  expect(server.received.at(-1)?.headers['x-khoa']).toBe(FIRST);
  await send(page);
  await expect.poll(() => server.received.length).toBe(2);
  expect(aws.actions()).toEqual([
    'GetSessionToken',
    'GetSessionToken',
    'AssumeRole',
    'GetSecretValue',
  ]);
  expect(
    await filesWith(bridge.folder, [FIRST, 'tam-AssumeRole', 'phien-GetSessionToken']),
  ).toEqual([]);
  await aws.stop();
});

test('fetch with the op command, saying clearly when the command or account is missing', async ({
  openApp,
  workspace,
  bridge,
  server,
}) => {
  await writeOp(bridge.folder, `printf '%s' '${FIRST}'`);
  await addRequest(workspace, `${server.url}/echo`);
  const id = await connect(
    workspace,
    { kind: 'onePassword', signIn: 'app', account: '' },
    'op://Công ty/Stripe/mật khẩu',
  );
  const page = await openApp();
  await openRequest(page);
  await send(page);
  await expect(status(page, '200 OK')).toBeVisible();
  const received = String(server.received.at(-1)?.headers['x-khoa']);
  expect(received).toBe(FIRST);

  await writeOp(bridge.folder, "echo '[ERROR] No accounts configured' >&2; exit 1");
  await workspace.call('keystore.forget', { id });
  await send(page);
  await expect(page.getByText(/Integrate with 1Password CLI/).first()).toBeVisible();

  await rm(join(bridge.folder, 'nha/.local/bin/op'));
  await send(page);
  await expect(page.getByText(/brew install 1password-cli/).first()).toBeVisible();
  expect(server.received).toHaveLength(1);
});

test('bulk add from a folder, then delete the store and undo', async ({
  openApp,
  workspace,
  vault,
  server,
}) => {
  vault.secrets.set('app/prod', { password: FIRST });
  vault.secrets.set('app/stripe', { key: SECOND, webhook: THIRD });
  await addRequest(workspace, `${server.url}/echo`);
  await connect(
    workspace,
    hashiCorp(vault, { method: 'token', fromFile: false }),
    'kv2:secret:app/prod#password',
    { token: TOKEN },
  );
  await workspace.call('vault.add', { name: 'stripe.key', value: 'da-co-san' });
  const page = await openApp();
  await openVaultTab(page);
  await section(page, 'External stores');
  await page.getByRole('button', { name: 'Add items from the store…' }).click();
  const dialog = page.getByRole('dialog', { name: 'Add items from “Kho công ty”' });
  await dialog.getByRole('button', { name: 'secret/' }).click();
  await dialog.getByRole('button', { name: 'app/' }).click();
  await dialog.getByRole('checkbox', { name: 'Select all 2 here' }).click();
  await expect(dialog.getByRole('checkbox', { name: 'stripe' })).toBeChecked();
  await dialog.getByRole('button', { name: /Next/ }).click();
  const list = dialog.getByRole('list', { name: 'Items to add' });
  await expect(list).toContainText('Already added: Khóa prod');
  const names = list.getByRole('textbox');
  await expect(names).toHaveCount(2);
  await expect(names.first()).toHaveValue('stripe.key 2');
  await expect(names.last()).toHaveValue('stripe.webhook');
  await expect(dialog).not.toContainText(SECOND);
  await dialog.getByRole('textbox', { name: 'Only sent to' }).fill('api.vi-du.vn');
  await dialog.getByRole('button', { name: 'Add 2 items' }).click();
  await expect(page.getByText('Added 2 items to the vault')).toBeVisible();

  await page.getByRole('button', { name: 'More actions for Kho công ty' }).click();
  await page.getByRole('menuitem', { name: 'Delete' }).click();
  await expect(
    page.getByText("3 items in the vault came from this store and can't be used for now."),
  ).toBeVisible();
  await section(page, 'Items');
  await expect(page.getByRole('row', { name: /Khóa prod/ })).toContainText('The store was deleted');
  await page.getByRole('button', { name: 'Undo' }).click();
  await expect(page.getByRole('row', { name: /Khóa prod/ })).toContainText('Kho công ty');
});

test('connect a store by keyboard only, and focus does not fall out as the dialog changes steps', async ({
  openApp,
  vault,
}) => {
  const page = await openApp();
  await openVaultTab(page);
  await section(page, 'External stores');
  await page.getByRole('button', { name: 'Connect a store' }).first().focus();
  await page.keyboard.press('Enter');
  await expect(page.getByRole('button', { name: /HashiCorp Vault/ })).toBeFocused();
  await page.keyboard.press('Enter');
  await expect(page.getByRole('textbox', { name: 'Store name' })).toBeFocused();
  await page.keyboard.type('Vault phím');
  await page.keyboard.press('Tab');
  await page.keyboard.type(vault.url);
  await page.getByRole('combobox', { name: 'Sign-in method' }).click();
  await page.getByRole('option', { name: 'Paste a token' }).click();
  await page.getByLabel('Token', { exact: true }).fill(TOKEN);
  await page.keyboard.press('Enter');
  await expect(page.getByText('Store “Vault phím” is ready')).toBeVisible();

  await page.getByRole('button', { name: 'Add items from the store…' }).press('Enter');
  await page.getByRole('dialog').getByRole('button', { name: 'secret/' }).press('Enter');
  await expect(page.getByRole('dialog').getByText('Nothing here')).toBeVisible();
});

test('a bad token is reported by the store and replaced right on that row', async ({
  openApp,
  workspace,
  vault,
}) => {
  vault.secrets.set('app/prod', { password: FIRST });
  const token = hashiCorp(vault, { method: 'token', fromFile: false });
  await connect(workspace, token, 'kv2:secret:app/prod#password', { token: 'token-da-het-han' });
  const page = await openApp();
  await openVaultTab(page);
  await section(page, 'External stores');
  const row = page.getByRole('listitem').filter({ hasText: 'Kho công ty' });
  await row.getByRole('button', { name: 'Check', exact: true }).click();
  await expect(row).toContainText('The token has expired or no longer works');
  await row.getByRole('button', { name: 'Replace token…' }).click();
  await page.getByLabel('New token').fill(TOKEN);
  await page.keyboard.press('Enter');
  await expect(row).toContainText('Connected, signed in as thu');
  await expect(row).toContainText('Ready');

  await page.getByRole('button', { name: 'More actions for Kho công ty' }).click();
  await page.getByRole('menuitem', { name: 'Edit…' }).click();
  await page.getByRole('textbox', { name: 'URL' }).fill('https://noi-khac.vi-du.vn');
  await expect(page.getByText(/The URL changed, so type the credentials again/)).toBeVisible();
});

test('a sign-in stopped elsewhere is said in the dialog, which closes when the store is deleted', async ({
  openApp,
  workspace,
  vault,
}) => {
  vault.holdLogin();
  const redirect = 'http://127.0.0.1/oidc/callback';
  const auth = { method: 'oidc', mount: '', role: '', redirect };
  const id = await connect(workspace, hashiCorp(vault, auth), 'kv2:secret:app/prod#password');
  const page = await openApp();
  await openVaultTab(page);
  await section(page, 'External stores');
  const row = page.locator('[data-store="Kho công ty"]');
  await row.getByRole('button', { name: 'Sign in' }).click();
  const dialog = page.getByRole('dialog', { name: 'Sign in to “Kho công ty”' });
  await expect(dialog.getByRole('button', { name: 'Open the page again' })).toBeVisible();
  await expect(row).toContainText('Signing in');
  await workspace.call('keystore.cancel', { id });
  await expect(dialog.getByRole('alert')).toContainText('was stopped');
  await dialog.getByRole('button', { name: 'Try again' }).click();
  await expect(dialog.getByRole('button', { name: 'Open the page again' })).toBeVisible();
  await expect(dialog.getByRole('alert')).toHaveCount(0);
  await workspace.call('keystore.remove', { id });
  await expect(dialog).toHaveCount(0);
});

test('the command line links, tests and runs with the same data', async ({
  workspace,
  vault,
  bridge,
  server,
}) => {
  vault.secrets.set('app/prod', { password: FIRST });
  await addRequest(workspace, `${server.url}/echo`);
  await workspace.call('keystore.add', {
    name: 'Kho công ty',
    config: hashiCorp(vault, { method: 'token', fromFile: false }),
    credentials: { token: TOKEN },
  });
  const run = (args: string[]) =>
    promisify(execFile)(commandLine, args, {
      cwd: workspace.path,
      env: {
        PATH: process.env.PATH,
        HOME: join(bridge.folder, 'nha'),
        S1POST_DATA: join(bridge.folder, 'data'),
      },
    });
  await run(['secret', 'link', 'Khóa prod', '--from', 'Kho công ty', '--at', 'secret/app/prod']);
  const checked = await run(['secret', 'check']);
  expect(checked.stdout).toBe(`Khóa prod: fetched, ${FIRST.length} characters\n`);
  const ran = await run(['run', 'collections/thanh-toan']);
  expect(`${ran.stdout}${ran.stderr}`).not.toContain(FIRST);
  expect(server.received.at(-1)?.headers['x-khoa']).toBe(FIRST);
});
