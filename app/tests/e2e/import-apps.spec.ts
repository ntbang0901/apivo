import { cp, mkdir, readdir, readFile, writeFile } from 'node:fs/promises';
import { createServer } from 'node:http';
import type { AddressInfo } from 'node:net';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import { expect, type TestWorkspace, test } from './app';

const fixtures = join(import.meta.dirname, '../../../crates/exchange/tests/fixtures');

interface Api {
  url: string;
  received: { path: string; headers: Record<string, unknown> }[];
  stop(): void;
}

/** The server answers exactly what the sample scripts expect, by path. */
async function serve(replies: Record<string, unknown>): Promise<Api> {
  const received: Api['received'] = [];
  const server = createServer((request, response) => {
    const { pathname } = new URL(request.url ?? '/', 'http://localhost');
    received.push({ path: pathname, headers: request.headers });
    const reply = replies[pathname];
    response.writeHead(reply ? 200 : 404, { 'content-type': 'application/json' });
    response.end(JSON.stringify(reply ?? {}));
  });
  await new Promise<void>((done) => server.listen(0, '127.0.0.1', done));
  return {
    url: `http://127.0.0.1:${(server.address() as AddressInfo).port}`,
    received,
    stop: () => {
      server.closeAllConnections();
      server.close();
    },
  };
}

/** Copies the sample files into `to`, replacing the fake address with the test server's. */
async function copyFixtures(names: string[], to: string, url: string): Promise<void> {
  await mkdir(to, { recursive: true });
  for (const name of names) {
    await cp(join(fixtures, name), join(to, name.split('/').at(-1) as string), { recursive: true });
  }
  const entries = await readdir(to, { recursive: true, withFileTypes: true });
  for (const entry of entries.filter((one) => one.isFile())) {
    const path = join(entry.parentPath, entry.name);
    const text = await readFile(path, 'utf8');
    await writeFile(path, text.replaceAll('__BASE__', url));
  }
}

async function everyFile({ path }: TestWorkspace): Promise<string> {
  const entries = await readdir(path, { recursive: true, withFileTypes: true });
  const texts = entries
    .filter((entry) => entry.isFile())
    .map((entry) => readFile(join(entry.parentPath, entry.name), 'utf8'));
  return (await Promise.all(texts)).join('\n');
}

async function givePath(page: Page, path: string): Promise<void> {
  await page.getByRole('textbox', { name: 'Full path' }).fill(path);
  await page.keyboard.press('Enter');
}

async function importFolder(page: Page, path: string): Promise<void> {
  await page.keyboard.press('Meta+o');
  await page.getByRole('button', { name: 'Choose a folder', exact: true }).click();
  await givePath(page, path);
  await page.getByRole('button', { name: /^Import \d/ }).click();
}

async function chooseEnvironment(page: Page, name: string): Promise<void> {
  // The just imported environment may already be pinned as the collection's default.
  const current = page.getByRole('button', { name: `Environment: ${name}` });
  if (await current.isVisible()) return;
  await page.keyboard.press('Meta+e');
  const picker = page.getByRole('dialog', { name: 'Choose environment' });
  await picker.getByRole('button', { name, exact: true }).click();
  await expect(picker).toBeHidden();
}

/** Opens each level of the tree, the last being the request to send. */
async function openRequest(page: Page, path: RegExp[]): Promise<void> {
  const item = (name: RegExp) => page.getByRole('treeitem', { name }).first();
  for (const folder of path.slice(0, -1)) {
    if ((await item(folder).getAttribute('aria-expanded')) !== 'true') await item(folder).click();
  }
  await item(path.at(-1) as RegExp).dblclick();
}

async function send(page: Page): Promise<void> {
  await page.getByRole('button', { name: 'Send', exact: true }).filter({ visible: true }).click();
}

async function expectPassed(page: Page, count: number): Promise<void> {
  const response = page
    .getByRole('tablist', { name: 'Response sections' })
    .filter({ visible: true });
  await response.getByRole('tab', { name: /Test results/ }).click();
  await expect(page.getByRole('radio', { name: `Passed ${count}` })).toBeVisible();
  await expect(page.getByRole('radio', { name: 'Failed 0' })).toBeVisible();
}

interface Case {
  app: string;
  files: string[];
  environment: string;
  login: RegExp[];
  request: RegExp[];
  replies: Record<string, unknown>;
  /** The number of checks of the request sent after signing in. */
  passed: number;
  /** The header that request must carry to the server. */
  headers: Record<string, string>;
  secrets: string[];
}

const CASES: Case[] = [
  {
    app: 'Insomnia',
    files: ['insomnia/export-v4.json'],
    environment: 'Thử',
    login: [/Cửa hàng/, /Đăng nhập/],
    request: [/Cửa hàng/, /Đơn hàng/, /Danh sách/],
    replies: { '/login': { session: 's-1' }, '/v1/orders': { items: [] } },
    passed: 2,
    headers: { authorization: 'Bearer tok-moi-truong-thu-92x', 'x-folder': 'thử' },
    secrets: ['tok-moi-truong-thu-92x', 'mat-khau-kho-doan-55', 'bi-mat-cua-app-1234'],
  },
  {
    app: 'Hoppscotch',
    files: ['hoppscotch/collection.json', 'hoppscotch/environments.json'],
    environment: 'Thử',
    login: [/Cửa hàng Hopp/, /Đăng nhập/],
    request: [/Cửa hàng Hopp/, /^Đơn/, /Chi tiết/],
    replies: { '/login': { token: 'phien-hopp' }, '/orders/42': { name: 'Lan' } },
    passed: 2,
    headers: { authorization: 'Bearer phien-hopp', 'x-folder': 'có' },
    secrets: ['mat-khau-hopp-thu-33', 'bi-mat-oauth-hopp-7', 'khoa-moi-truong-55x'],
  },
  {
    app: 'Thunder Client',
    files: ['thunder/thunder-collection_shop.json', 'thunder/thunder-environment_staging.json'],
    environment: 'Thử',
    login: [/Kho Thunder/, /Đăng nhập/],
    request: [/Kho Thunder/, /^Đơn/, /Danh sách/],
    replies: {
      '/login': { token: 'phien-thunder' },
      '/orders': { items: [{ id: 3, name: 'Cà phê' }] },
    },
    passed: 11,
    headers: { authorization: 'Bearer phien-thunder', 'x-folder': 'có' },
    secrets: ['mat-khau-thunder-66', 'mat-khau-db-thunder-9'],
  },
  {
    app: 'Bruno',
    files: ['bruno/shop'],
    environment: 'Staging',
    login: [/Warehouse/, /Log in/],
    request: [/Warehouse/, /Orders/, /List orders/],
    replies: {
      '/login': { token: 'phien-moi' },
      '/orders/hn': { items: [{ id: 7, name: 'Cà phê' }] },
    },
    passed: 9,
    headers: { authorization: 'Bearer phien-moi', 'x-key': 'bi-mat-trong-dot-env-41' },
    secrets: ['bi-mat-trong-dot-env-41'],
  },
  {
    app: 'file .http',
    files: ['http'],
    environment: 'dev',
    login: [/^api/, /login/],
    request: [/^api/, /orders/],
    replies: { '/api/login': { token: 'phien-http' }, '/api/orders': { items: [1] } },
    passed: 1,
    headers: { authorization: 'Bearer phien-http', 'x-saved': 'phien-http' },
    secrets: ['mat-khau-rieng-tu-61', 'khoa-viet-thang-trong-file-23'],
  },
];

for (const one of CASES) {
  test(`coming from ${one.app}: import, send a request, and its tests pass`, async ({
    openApp,
    workspace,
    bridge,
  }) => {
    const api = await serve(one.replies);
    const folder = join(bridge.folder, 'tu-app-cu');
    await copyFixtures(one.files, folder, api.url);
    const page = await openApp();
    await importFolder(page, one.files[0] === 'bruno/shop' ? join(folder, 'shop') : folder);
    const done = page.getByRole('button', { name: 'Done', exact: true });
    await done.click();

    await openRequest(page, one.login);
    await chooseEnvironment(page, one.environment);
    await send(page);
    if (one.app === 'Bruno') {
      await page.getByRole('textbox', { name: 'Username' }).fill('lan');
      await page.keyboard.press('Enter');
    }
    await expect(page.getByText('200 OK').filter({ visible: true })).toBeVisible();
    await openRequest(page, one.request);
    await send(page);
    await expectPassed(page, one.passed);

    // Node reads header bytes as latin1, while the app sends UTF-8.
    const sent = Object.entries(api.received.at(-1)?.headers ?? {}).map(([name, value]) => [
      name,
      Buffer.from(String(value), 'latin1').toString(),
    ]);
    expect(Object.fromEntries(sent)).toMatchObject(one.headers);
    const texts = await everyFile(workspace);
    for (const secret of one.secrets) expect(texts).not.toContain(secret);
    api.stop();
  });
}

test('a HAR file with tokens: after importing no workspace file holds them', async ({
  openApp,
  workspace,
  bridge,
}) => {
  const folder = join(bridge.folder, 'ban-ghi');
  await copyFixtures(['har/shop.har'], folder, 'https://shop.test');
  const page = await openApp();
  await page.keyboard.press('Meta+o');
  await page.getByRole('button', { name: 'Choose files', exact: true }).click();
  await givePath(page, join(folder, 'shop.har'));
  await expect(page.getByRole('switch', { name: 'API calls only' })).toBeVisible();
  await page.getByRole('button', { name: /^Import \d/ }).click();
  await expect(page.getByRole('button', { name: 'Done', exact: true })).toBeVisible();
  const texts = await everyFile(workspace);
  expect(texts).toContain('{{');
  for (const secret of ['mat-khau-cua-Lan-8x', 'tok-Zq8-phien-lam-viec']) {
    expect(texts).not.toContain(secret);
  }
});

test('find Insomnia data on the machine and import it', async ({ openApp, bridge }) => {
  // The engine's HOME is a fake folder, so default places are inside it.
  const base = process.platform === 'darwin' ? 'Library/Application Support' : '.config';
  const data = join(bridge.folder, 'nha', base, 'Insomnia');
  await cp(join(fixtures, 'insomnia/data'), data, { recursive: true });
  const page = await openApp();
  await page.keyboard.press('Meta+o');
  await page.getByRole('button', { name: 'Migrate from another app…' }).click();
  await page.getByRole('button', { name: 'Look on this machine: Insomnia' }).click();
  await expect(page.getByText('1 request')).toBeVisible();
  await page.getByRole('button', { name: /^Preview .*Insomnia/ }).click();
  await page.getByRole('button', { name: /^Import \d/ }).click();
  await page.getByRole('button', { name: 'Done', exact: true }).click();
  await expect(page.getByRole('treeitem', { name: /Trên máy/ })).toBeVisible();
});

test('a short window still shows the whole reason a file is broken', async ({
  openApp,
  bridge,
}) => {
  const folder = join(bridge.folder, 'ban-ghi');
  await copyFixtures(['har/shop.har'], folder, 'https://shop.test');
  await writeFile(join(folder, 'hong.har'), '{"log":{"entries":[{"request":');
  const page = await openApp();
  await page.setViewportSize({ width: 880, height: 300 });
  await page.keyboard.press('Meta+o');
  await page.getByRole('button', { name: 'Choose a folder', exact: true }).click();
  await givePath(page, folder);
  await page.getByText('hong.har').click();
  const reason = page.getByText('On line 1, column 30');
  await reason.waitFor();
  // Text cut off by its box still has a size, so ask what is drawn at that very point.
  const isDrawn = await reason.evaluate((element) => {
    const { x, y, width, height } = element.getBoundingClientRect();
    return element.contains(document.elementFromPoint(x + width / 2, y + height / 2));
  });
  expect(isDrawn).toBe(true);
});
