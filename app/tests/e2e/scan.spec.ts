import { execFileSync } from 'node:child_process';
import { mkdir, readdir, readFile, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import type { Doc, Spot } from '../../src/engine/api';
import { blankCollection, blankRequest } from '../../src/state/blank';
import { expect, type TestWorkspace, test } from './app';

/** Fake keys are assembled at run time, since the machine's scanner blocks keys written in source. */
const KEY = `ghp_${'q7Rm2Kx9Tb4Wn8Lp3Vd6Hs1Fz5Ja0Ec7Ug2X'}`;

async function everyFile(folder: string): Promise<string> {
  const entries = await readdir(folder, { withFileTypes: true, recursive: true });
  // A temporary file of a write can vanish before it is read.
  const files = entries.filter(
    (one) => one.isFile() && !one.parentPath.includes('.git') && !one.name.endsWith('.tmp'),
  );
  const texts = files.map((one) => readFile(join(one.parentPath, one.name), 'utf8'));
  return (await Promise.all(texts)).join('\n');
}

async function prepare(workspace: TestWorkspace, url: string): Promise<void> {
  execFileSync('git', ['init', '-q'], { cwd: workspace.path });
  const collection = await workspace.add({ kind: 'collection', ...blankCollection('Kho sách') });
  const request = { ...blankRequest({ name: 'Danh sách', url }) };
  await workspace.add({ kind: 'request', ...request }, { parent: collection });
}

async function openRequest(page: Page): Promise<void> {
  const collection = page.getByRole('treeitem', { name: /Kho sách/ });
  if ((await collection.getAttribute('aria-expanded')) !== 'true') await collection.click();
  await page.getByRole('treeitem', { name: /Danh sách/ }).dblclick();
  await page.getByRole('tab', { name: 'Headers' }).filter({ visible: true }).click();
}

const cell = (page: Page, name: string) =>
  page.getByRole('combobox', { name, exact: true }).filter({ visible: true });

async function pasteHeader(page: Page): Promise<void> {
  await cell(page, 'Name, row 1').click();
  await page.keyboard.insertText('Authorization');
  await cell(page, 'Value, row 1').click();
  await page.keyboard.insertText(`token ${KEY}`);
  await page.keyboard.press('Escape');
}

const notice = (page: Page) =>
  page.getByRole('status').filter({ hasText: 'Header Authorization holds' });
const scanned = (page: Page) =>
  page.waitForResponse((reply) => Boolean(reply.request().postData()?.includes('scan.check')));

test('pasting a key into a header and saving warns; store it in a variable and it still sends', async ({
  openApp,
  workspace,
  server,
}) => {
  await prepare(workspace, `${server.url}/echo`);
  const page = await openApp();
  await openRequest(page);
  await pasteHeader(page);
  await page.keyboard.press('Meta+s');

  await expect(notice(page)).toBeVisible();
  await expect(notice(page)).toContainText('This file goes into Git');
  await expect(notice(page)).not.toContainText(KEY);
  expect(await everyFile(workspace.path)).toContain(KEY);
  await notice(page).getByRole('button', { name: 'Other ways to resolve it' }).click();
  await page.getByRole('menuitem', { name: 'Open exposed secrets' }).click();
  await expect(page.getByText('Never scanned')).toBeVisible();
  await page.getByRole('tab', { name: /Danh sách/ }).click();
  await notice(page).getByRole('button', { name: 'Move to a secret variable' }).click();

  await expect(page.getByText('Kept in github_pat, replaced 1 place')).toBeVisible();
  await expect(notice(page)).toHaveCount(0);
  await expect(cell(page, 'Value, row 1')).toHaveText('token {{github_pat}}');
  expect(await everyFile(workspace.path)).not.toContain(KEY);
  await page.getByRole('button', { name: 'Send', exact: true }).click();
  await expect.poll(() => server.received.at(-1)?.headers.authorization).toBe(`token ${KEY}`);
});

test('once said not a secret, reopening the app does not warn again', async ({
  openApp,
  workspace,
  server,
}) => {
  await prepare(workspace, `${server.url}/echo`);
  let page = await openApp();
  await openRequest(page);
  await pasteHeader(page);
  await page.keyboard.press('Meta+s');
  const ignore = notice(page).getByRole('button', { name: 'Not a secret' });
  await ignore.click();
  await expect(notice(page)).toHaveCount(0);
  await page.getByRole('button', { name: 'Undo' }).click();
  await expect(notice(page)).toBeVisible();
  expect(await readdir(workspace.path)).not.toContain('.s1post-scan');
  await ignore.click();
  await expect(notice(page)).toHaveCount(0);
  const files = await everyFile(workspace.path);
  expect(files.split(KEY)).toHaveLength(2);

  page = await openApp();
  const answered = scanned(page);
  await openRequest(page);
  await answered;
  await expect(cell(page, 'Value, row 1')).toHaveText(`token ${KEY}`);
  await expect(notice(page)).toHaveCount(0);
});

test('in block mode the file does not change until handled, and typed text stays', async ({
  openApp,
  workspace,
  server,
}) => {
  await prepare(workspace, `${server.url}/echo`);
  await workspace.call('scan.setMode', { mode: 'block' });
  let page = await openApp();
  await openRequest(page);
  await pasteHeader(page);
  await expect(notice(page)).toContainText('not written to the file');
  await page.keyboard.press('Meta+s');
  await expect(
    page.getByText(/Not written to the file because a secret is still in plain text/),
  ).toBeVisible();
  expect(await everyFile(workspace.path)).not.toContain(KEY);

  page = await openApp();
  await openRequest(page);
  await expect(cell(page, 'Value, row 1')).toHaveText(`token ${KEY}`);
  await notice(page).getByRole('button', { name: 'Move to a secret variable' }).click();
  await expect(cell(page, 'Value, row 1')).toHaveText('token {{github_pat}}');
  await page.keyboard.press('Meta+s');
  await expect.poll(() => everyFile(workspace.path)).toContain('{{github_pat}}');
  expect(await everyFile(workspace.path)).not.toContain(KEY);
});

/** Everything the app keeps on the machine: database and log. The secret store here is encrypted. */
async function appData(folder: string): Promise<string> {
  const entries = await readdir(folder, { withFileTypes: true, recursive: true });
  const files = entries.filter((one) => one.isFile());
  const texts = files.map((one) => readFile(join(one.parentPath, one.name), 'latin1'));
  return (await Promise.all(texts)).join('\n');
}

const OTHER = `ghp_${'M4nB8vC2xZ6lK0jH5gF9dS3aP7oI1uY4tR8eW'}`;

async function addKeys(
  add: (doc: Doc, place?: Spot) => Promise<string>,
  group: string,
  keys: string[],
) {
  for (const [index, key] of keys.entries()) {
    const request = blankRequest({ name: `Đơn ${index + 1}`, url: 'https://api.vidu.vn/don' });
    const headers = [
      { name: 'Authorization', value: `token ${key}`, description: '', enabled: true },
    ];
    await add({ kind: 'request', ...request, headers }, { parent: group });
  }
}

test('scan every workspace, group by value and store at once', async ({
  openApp,
  workspace,
  bridge,
}) => {
  const second = join(bridge.folder, 'kho-hai');
  const { id } = await bridge.call('workspace.create', { path: second, name: 'Kho hai' });
  const inSecond = async (doc: Doc, place: Spot = {}) =>
    (await bridge.call('item.create', { doc, place }, id)).id;
  const books = await workspace.add({ kind: 'collection', ...blankCollection('Kho sách') });
  await addKeys(workspace.add, books, [KEY, OTHER]);
  const films = await inSecond({ kind: 'collection', ...blankCollection('Phim') });
  await addKeys(inSecond, films, [KEY]);

  const page = await openApp();
  await page.keyboard.press('Meta+k');
  await page.keyboard.type('Open exposed secrets');
  await page.keyboard.press('Enter');
  await expect(page.getByText('Never scanned')).toBeVisible();
  await page.getByRole('button', { name: 'Scan every workspace' }).click();

  const rows = page.getByRole('list', { name: 'Exposed secrets' }).getByRole('listitem');
  await expect(rows).toHaveCount(2);
  await expect(page.getByText(/in 2 workspaces/)).toBeVisible();
  await expect(rows.filter({ hasText: '2 places' })).toContainText('Cửa hàng sách, Kho hai');
  await expect(page.locator('body')).not.toContainText(KEY);
  const data = await appData(join(bridge.folder, 'data'));
  expect(data).not.toContain(KEY);
  expect(data).not.toContain(OTHER);

  await rows
    .filter({ hasText: '2 places' })
    .getByRole('button', { name: 'GitHub personal access token' })
    .click();
  await expect(rows.filter({ hasText: '2 places' })).toContainText('Header Authorization');
  await page.getByRole('checkbox', { name: 'Select all' }).click();
  await page.getByRole('button', { name: 'Move to a secret variable' }).first().click();

  await expect(page.getByText(/Kept in .*, replaced 3 places/)).toBeVisible();
  await expect(page.getByText('Nothing under this filter')).toBeVisible();
  for (const folder of [workspace.path, second]) {
    const files = await everyFile(folder);
    expect(files).not.toContain(KEY);
    expect(files).not.toContain(OTHER);
  }
  await page.getByRole('radio', { name: 'Resolved' }).click();
  await expect(rows).toHaveCount(2);
  await expect(rows.first()).toContainText('Moved');
  expect(await appData(join(bridge.folder, 'data'))).not.toContain(KEY);
});

test('items about to be committed holding keys: the Git panel says first, and after storing the commit has none', async ({
  openApp,
  workspace,
  server,
  bridge,
}) => {
  const home = join(bridge.folder, 'nha');
  await mkdir(home, { recursive: true });
  const config = join(home, '.gitconfig');
  await writeFile(config, '[user]\n\tname = Người Thử\n\temail = thu@example.test\n');
  await prepare(workspace, `${server.url}/echo`);
  const books = await workspace.add({ kind: 'collection', ...blankCollection('Đơn hàng') });
  await addKeys(workspace.add, books, [KEY]);
  const git = (...args: string[]) =>
    execFileSync('git', args, {
      cwd: workspace.path,
      env: { ...process.env, HOME: home, GIT_CONFIG_GLOBAL: config, GIT_CONFIG_NOSYSTEM: '1' },
      encoding: 'utf8',
    });

  const page = await openApp();
  await page.getByRole('button', { name: 'Git', exact: true }).click();
  const warning = page.getByRole('status').filter({ hasText: 'plain-text secrets' });
  await expect(warning).toContainText('Header Authorization in “Đơn 1”');
  await expect(warning).not.toContainText(KEY);
  await warning.getByRole('button', { name: 'Move to a secret variable' }).click();
  await expect(warning).toHaveCount(0);
  await page.getByRole('textbox', { name: 'Commit message' }).fill('Thêm đơn');
  await page.getByRole('button', { name: /^Commit \d+ items?$/ }).click();
  await expect(page.getByText('No changes')).toBeVisible();
  expect(git('log', '-p', '--all')).toContain('{{github_pat}}');
  expect(git('log', '-p', '--all')).not.toContain(KEY);
});

test('a key once committed must be revoked, although the file is clean now', async ({
  openApp,
  workspace,
  bridge,
}) => {
  const home = join(bridge.folder, 'nha');
  await mkdir(home, { recursive: true });
  const config = join(home, '.gitconfig');
  await writeFile(config, '[user]\n\tname = Người Thử\n\temail = thu@example.test\n');
  const git = (...args: string[]) =>
    execFileSync('git', args, {
      cwd: workspace.path,
      env: { ...process.env, HOME: home, GIT_CONFIG_GLOBAL: config, GIT_CONFIG_NOSYSTEM: '1' },
    });
  git('init', '-q');
  const books = await workspace.add({ kind: 'collection', ...blankCollection('Đơn hàng') });
  const request = blankRequest({ name: 'Đơn cũ', url: 'https://api.vidu.vn/don' });
  const headers = [
    { name: 'Authorization', value: `token ${KEY}`, description: '', enabled: true },
  ];
  const id = await workspace.add({ kind: 'request', ...request, headers }, { parent: books });
  git('add', '-A');
  git('commit', '-qm', 'có khóa');
  await workspace.call('item.save', { id, doc: { kind: 'request', ...request } });
  git('add', '-A');
  git('commit', '-qm', 'bỏ khóa');

  const page = await openApp();
  await page.keyboard.press('Meta+k');
  await page.keyboard.type('Open exposed secrets');
  await page.keyboard.press('Enter');
  await page.getByRole('button', { name: 'Search Git history' }).click();
  await expect(page.getByText('Found 1 value that had been committed')).toBeVisible();
  const row = page.getByRole('list', { name: 'Exposed secrets' }).getByRole('listitem');
  await expect(row).toContainText('revoke the key');
  await expect(row).toContainText('No longer in any file');
  await expect(row.getByRole('button', { name: 'Manage keys' })).toBeVisible();
  expect(await appData(join(bridge.folder, 'data'))).not.toContain(KEY);
});

test('keys in SQL and in mocks are warned about too, opening the right field and storing', async ({
  openApp,
  workspace,
}) => {
  execFileSync('git', ['init', '-q'], { cwd: workspace.path });
  const query = `SELECT '${KEY}' AS khoa`;
  const view = { id: 'v1', name: 'tra khóa', description: '', query };
  await workspace.add({
    kind: 'dataset',
    name: 'Đối soát',
    description: '',
    sources: [],
    views: [view],
  });
  const quiet = { name: 'default', default: true, pins: {}, faults: { only: [] } };
  const broken = { name: 'hong', default: false, pins: {} };
  await workspace.add({
    kind: 'mock',
    name: 'Cổng giả',
    description: '',
    collection: null,
    environment: null,
    address: null,
    port: 4500,
    cors: true,
    match: { body: false, headers: [], loose: false },
    scenarios: [quiet, { ...broken, faults: { status: 500, only: ['/ok', `/goi/${KEY}`] } }],
  });

  const page = await openApp();
  await page.getByRole('button', { name: 'Git', exact: true }).click();
  const commit = page.getByRole('status').filter({ hasText: 'plain-text secrets' });
  await commit.getByRole('button', { name: 'Scenarios in “Cổng giả”' }).click();
  const only = page.getByRole('textbox', { name: /Only apply to these endpoints/ });
  await expect(only).toBeFocused();
  await expect(only).toHaveValue(`/ok\n/goi/${KEY}`);

  await commit.getByRole('button', { name: 'SQL query in “Đối soát”' }).click();
  const notice = page.getByRole('status').filter({ hasText: 'SQL query holds' });
  await expect(notice).toBeVisible();
  const sql = page.getByRole('textbox', { name: 'SQL query' }).filter({ visible: true });
  await expect(sql).toContainText(KEY);
  await notice.getByRole('button', { name: 'Other ways to resolve it' }).click();
  await expect(page.getByRole('menuitem', { name: 'Open exposed secrets' })).toBeVisible();
  await expect(page.getByRole('menuitem', { name: 'Move to the vault…' })).toHaveCount(0);
  await page.keyboard.press('Escape');
  await notice.getByRole('button', { name: 'Move to a secret variable' }).click();

  // Mock addresses do not substitute variables, so that has to be said rather than silently replaced wrongly.
  await expect(
    page.getByText(/1 place could not be replaced, for example in “Cổng giả”/),
  ).toBeVisible();
  await expect(notice).toHaveCount(0);
  await expect(sql).toContainText("'{{github_pat}}'");
  await page.getByRole('button', { name: 'Run', exact: true }).filter({ visible: true }).click();
  await expect(page.getByRole('gridcell', { name: KEY })).toBeVisible();
});
