import { execFileSync } from 'node:child_process';
import { readdir, readFile, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import type { WebSocketDoc } from '../../src/engine/api';
import { blankCollection } from '../../src/state/blank';
import { socket } from '../kinds';
import { test as base, expect, type TestWorkspace } from './app';
import { startSelfSigned } from './secure';
import { type SocketServer, startSocketServer } from './socketServer';

const test = base.extend<{ sockets: SocketServer }>({
  // biome-ignore lint/correctness/noEmptyPattern: Playwright requires the first parameter to be an object
  sockets: async ({}, use) => {
    const sockets = await startSocketServer();
    await use(sockets);
    await sockets.stop();
  },
});

const address = (page: Page) =>
  page.getByRole('combobox', { name: 'URL' }).filter({ visible: true });
const messages = (page: Page) =>
  page.getByRole('listbox', { name: 'Messages' }).filter({ visible: true });
const status = (page: Page) =>
  page.locator('[role="status"][data-state]').filter({ visible: true });
const composer = (page: Page) =>
  page.getByRole('textbox', { name: 'Message content' }).filter({ visible: true });
const shown = (page: Page, name: string) =>
  page.getByRole('button', { name, exact: true }).filter({ visible: true });

/** A collection of WebSockets, each named after the path it calls. */
async function fill(workspace: TestWorkspace, list: Record<string, Partial<WebSocketDoc>>) {
  const collection = await workspace.add({
    kind: 'collection',
    ...blankCollection('Kết nối'),
    variables: [
      { name: 'phong', value: 'kho', enabled: true, secret: false, description: '' },
      { name: 'token', value: null, enabled: true, secret: true, description: '' },
    ],
  });
  for (const [name, change] of Object.entries(list)) {
    await workspace.add(socket({ name, ...change }), { parent: collection });
  }
  return collection;
}

async function openSocket(page: Page, name: string) {
  const collection = page.getByRole('treeitem', { name: /^Kết nối/ });
  if ((await collection.getAttribute('aria-expanded')) !== 'true') await collection.click();
  await page.getByRole('treeitem', { name }).dblclick();
  await expect(
    page.getByRole('textbox', { name: 'Item name' }).filter({ visible: true }),
  ).toHaveValue(name);
}

/** Switches workspace with the list on the top bar. */
async function switchTo(page: Page, from: string, to: string) {
  await page.getByRole('button', { name: from }).first().click();
  await page.getByText(to, { exact: true }).first().click();
  await expect(page.getByRole('button', { name: to }).first()).toBeVisible();
}

test('paste an address, connect, send with a variable, save, and reconnect after reopening', async ({
  openApp,
  workspace,
  sockets,
}) => {
  await fill(workspace, {});
  const page = await openApp();
  await page.keyboard.press('Meta+k');
  await page.keyboard.type(`${sockets.url}/echo`);
  await expect(page.getByRole('option', { selected: true })).toHaveText(
    `New WebSocket ${sockets.url}/echo`,
  );
  await page.keyboard.press('Enter');
  await expect(address(page)).toContainText('/echo');

  await page.keyboard.press('Meta+Enter');
  await expect(status(page)).toContainText('Connected');
  await composer(page).click();
  await page.keyboard.type('chào {{$guid}}');
  await page.keyboard.press('Meta+Enter');
  await expect(messages(page).getByRole('option')).toHaveCount(3);
  await expect(messages(page).getByRole('option').first()).toContainText(/chào [0-9a-f]{8}-/);
  await expect(composer(page)).toContainText('{{$guid}}');

  await page.keyboard.press('Meta+s');
  const dialog = page.getByRole('dialog', { name: 'Save item' });
  await expect(dialog.getByRole('textbox', { name: 'Name' })).toBeFocused();
  await page.keyboard.type('Vọng lại');
  await dialog.getByRole('button', { name: 'New collection' }).click();
  await page.keyboard.type('Kênh mới');
  await page.keyboard.press('Enter');
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect(page.getByRole('treeitem', { name: /Kênh mới/ })).toBeVisible();
  // Once saved the tab carries the file's ID, and the connected session has to follow.
  await expect(status(page)).toContainText('Connected');
  await expect(messages(page).getByRole('option')).toHaveCount(3);
  await shown(page, 'Disconnect').click();
  await expect(shown(page, 'Connect')).toBeVisible();

  const again = await openApp();
  await expect(address(again)).toContainText('/echo');
  await expect(composer(again)).toContainText('{{$guid}}');
  await again.keyboard.press('Meta+Enter');
  await expect(status(again)).toContainText('Connected');
  await expect.poll(() => sockets.visits.length).toBe(2);
});

test('the handshake carries the inherited token, typed headers, cookies and subprotocol', async ({
  openApp,
  workspace,
  sockets,
}) => {
  const collection = await fill(workspace, {
    'Xem header': {
      url: `${sockets.url}/headers`,
      headers: [
        { name: 'X-Phong', value: '{{phong}}', enabled: true, description: '' },
        { name: 'Connection', value: 'close', enabled: true, description: '' },
      ],
      connection: {
        protocols: ['gia.v2'],
        reconnectAttempts: null,
        reconnectIntervalMs: null,
        maxMessageMb: null,
      },
    },
  });
  const { doc } = await workspace.call('item.read', { id: collection });
  await workspace.call('item.save', {
    id: collection,
    doc: { ...doc, kind: 'collection', auth: { type: 'bearer', token: 'the-{{phong}}' } } as never,
  });
  const host = new URL(sockets.url).hostname;
  await workspace.call('cookies.put', {
    cookie: {
      name: 'phien',
      value: 'abc',
      domain: host,
      hostOnly: true,
      path: '/',
      expires: null,
      secure: false,
      httpOnly: false,
      sameSite: null,
    },
  });
  const page = await openApp();
  await openSocket(page, 'Xem header');
  await page
    .getByRole('tab', { name: /^Headers/ })
    .filter({ visible: true })
    .click();
  await expect(page.getByText('so this row is not sent')).toBeVisible();
  await shown(page, 'Connect').click();
  await expect(status(page)).toContainText('Subprotocol: gia.v2');
  const [visit] = sockets.visits;
  expect(visit?.headers).toMatchObject({
    authorization: 'Bearer the-kho',
    'x-phong': 'kho',
    cookie: 'phien=abc',
    'sec-websocket-protocol': 'gia.v2',
    connection: 'Upgrade',
    upgrade: 'websocket',
  });
});

test('a refusing, silent or redirecting server each says what happened', async ({
  openApp,
  workspace,
  sockets,
}) => {
  const at = (path: string, settings: Partial<WebSocketDoc['settings']> = {}) => ({
    url: `${sockets.url}${path}`,
    settings: { ...socket().settings, ...settings },
  });
  await fill(workspace, {
    'Bị cấm': at('/403'),
    'Im lặng': at('/silent', { timeoutMs: 700 }),
    'Chờ mãi': at('/silent', { timeoutMs: 0 }),
    'Chuyển hướng': at('/redirect'),
    'Không theo': at('/redirect', { followRedirects: false }),
  });
  const page = await openApp();
  const said = (text: string) => page.getByText(text).filter({ visible: true });

  await openSocket(page, 'Bị cấm');
  await shown(page, 'Connect').click();
  await expect(status(page)).toContainText('the server replied 403');
  await expect(
    said('The server refused the connection (403). Check the Authorization tab'),
  ).toBeVisible();
  await expect(said('thiếu quyền xem giá')).toBeVisible();
  await shown(page, 'Open Authorization').click();
  await expect(
    page.getByRole('tab', { name: 'Authorization' }).filter({ visible: true }),
  ).toHaveAttribute('aria-selected', 'true');

  await openSocket(page, 'Im lặng');
  await shown(page, 'Connect').click();
  await expect(said('The server sent nothing for more than 700 ms')).toBeVisible();

  await openSocket(page, 'Chờ mãi');
  await shown(page, 'Connect').click();
  await expect(status(page)).toContainText('Connecting…');
  await page.waitForTimeout(1500);
  await expect(status(page)).toContainText('Connecting…');
  await page.keyboard.press('Meta+.');
  await expect(status(page)).toContainText('Stopped connecting');

  await openSocket(page, 'Chuyển hướng');
  await shown(page, 'Connect').click();
  await expect(status(page)).toContainText('Connected');

  await openSocket(page, 'Không theo');
  await shown(page, 'Connect').click();
  await expect(said('server returned 302, redirecting to /echo')).toBeVisible();
});

test('a dropped connection retries the right number of times, Stop stops, a normal close does not retry', async ({
  openApp,
  workspace,
  sockets,
}) => {
  const retrying = (path: string, reconnectIntervalMs: number) => ({
    url: `${sockets.url}${path}`,
    connection: {
      protocols: [],
      reconnectAttempts: 2,
      reconnectIntervalMs,
      maxMessageMb: null,
    },
  });
  await fill(workspace, {
    'Hay đứt': retrying('/cut', 200),
    'Đợi lâu': retrying('/cut', 60_000),
    'Chào rồi đi': retrying('/close?code=1000&reason=xong+việc', 200),
  });
  const page = await openApp();
  const visits = (path: string) => sockets.visits.filter((one) => one.path === path).length;

  await openSocket(page, 'Hay đứt');
  await shown(page, 'Connect').click();
  await expect.poll(() => visits('/cut'), { timeout: 10_000 }).toBe(3);
  await expect(status(page)).toContainText('Connection lost');
  await page.waitForTimeout(700);
  expect(visits('/cut')).toBe(3);

  await openSocket(page, 'Đợi lâu');
  await shown(page, 'Connect').click();
  await expect(status(page)).toContainText('attempt 1 of 2');
  await status(page).getByRole('button', { name: 'Stop' }).click();
  await expect(status(page)).toContainText('Disconnected');
  expect(visits('/cut')).toBe(4);

  await openSocket(page, 'Chào rồi đi');
  await shown(page, 'Connect').click();
  await expect(status(page)).toContainText('The server closed the connection: 1000, xong việc');
  await expect(status(page)).toContainText('Normal close');
  await page.waitForTimeout(700);
  expect(visits('/close')).toBe(1);
});

test('binary, empty, 5 MB and invalid UTF-8 messages', async ({ openApp, workspace, sockets }) => {
  await fill(workspace, { 'Đủ kiểu': { url: `${sockets.url}/odd` } });
  const page = await openApp();
  await openSocket(page, 'Đủ kiểu');
  await shown(page, 'Connect').click();
  await expect(status(page)).toContainText('UTF-8', { timeout: 20_000 });
  const rows = messages(page).getByRole('option');
  await expect(rows.filter({ hasText: '6 B' })).toHaveCount(1);
  await rows.filter({ hasText: '6 B' }).click();
  const detail = page.getByRole('region', { name: 'Message details' });
  await expect(detail).toContainText('ff');
  await rows.filter({ hasText: /4\.77 MB/ }).click();
  await expect(detail).toContainText('"dài"');
  await expect(shown(page, 'Connect')).toBeVisible();
});

test('closing the tab disconnects; reloading keeps the session', async ({
  openApp,
  workspace,
  sockets,
}) => {
  await fill(workspace, { 'Vọng lại': { url: `${sockets.url}/echo` } });
  const page = await openApp();
  await openSocket(page, 'Vọng lại');
  await shown(page, 'Connect').click();
  await expect(status(page)).toContainText('Connected');
  await expect(page.getByRole('img', { name: 'Connected' })).toBeVisible();

  await page.reload();
  await expect(status(page)).toContainText('Connected');
  await composer(page).click();
  await page.keyboard.type('còn đó');
  await page.keyboard.press('Meta+Enter');
  await expect(messages(page).getByRole('option').first()).toContainText('còn đó');
  expect(sockets.visits).toHaveLength(1);

  await page.keyboard.press('Meta+w');
  await page.getByRole('button', { name: "Don't save" }).click();
  await expect.poll(() => sockets.visits[0]?.closedWith).toBe(1000);
});

test('switching workspaces disconnects, even with another window on this one', async ({
  openApp,
  workspace,
  sockets,
  bridge,
}) => {
  await bridge.call('workspace.create', { path: join(bridge.folder, 'khac'), name: 'Khác' });
  await fill(workspace, { 'Vọng lại': { url: `${sockets.url}/echo` } });
  const page = await openApp();
  await openSocket(page, 'Vọng lại');
  await shown(page, 'Connect').click();
  await expect(status(page)).toContainText('Connected');
  await switchTo(page, 'Cửa hàng sách', 'Khác');
  await expect.poll(() => sockets.visits[0]?.closedWith).toBe(1001);
  await switchTo(page, 'Khác', 'Cửa hàng sách');
  await expect(shown(page, 'Connect')).toBeVisible();
  await expect(status(page)).toHaveCount(0);
});

test('a token expired at reconnect says the server refused', async ({
  openApp,
  workspace,
  sockets,
}) => {
  const connection = {
    protocols: [],
    reconnectAttempts: 3,
    reconnectIntervalMs: 100,
    maxMessageMb: null,
  };
  await fill(workspace, { 'Hết hạn': { url: `${sockets.url}/expired`, connection } });
  const page = await openApp();
  await openSocket(page, 'Hết hạn');
  await shown(page, 'Connect').click();
  await expect(status(page)).toContainText("Couldn't connect, the server replied 401");
  await expect(messages(page)).toContainText(
    'Could not connect yet: the server refused the connection (401)',
  );
  expect(sockets.visits).toHaveLength(2);
});

test('a draft survives reopening the app and can connect', async ({
  openApp,
  workspace,
  sockets,
}) => {
  await fill(workspace, {});
  let page = await openApp();
  await page.getByRole('button', { name: 'WebSocket', exact: true }).first().click();
  await expect(address(page)).toBeFocused();
  await page.keyboard.type(`${sockets.url}/echo`);
  await composer(page).click();
  await page.keyboard.type('nháp đây');
  await page.waitForTimeout(1000);
  page = await openApp();
  await expect(composer(page)).toContainText('nháp đây');
  await shown(page, 'Connect and send').click();
  await expect(messages(page).getByRole('option').first()).toContainText('nháp đây');
});

test('the file edited outside while connected: merge when possible, choose when clashing', async ({
  openApp,
  workspace,
  sockets,
}) => {
  const collection = await workspace.add({ kind: 'collection', ...blankCollection('Kết nối') });
  const message = { type: 'text' as const, text: 'gốc' };
  const doc = socket({ name: 'Vọng lại', url: `${sockets.url}/echo`, message });
  const id = await workspace.add(doc, { parent: collection });
  const { path } = await workspace.call('item.read', { id });
  const page = await openApp();
  await openSocket(page, 'Vọng lại');
  await shown(page, 'Connect').click();
  await expect(status(page)).toContainText('Connected');
  await composer(page).click();
  await page.keyboard.press('Meta+ArrowRight');
  await page.keyboard.type(' của tôi');

  const before = await readFile(path, 'utf8');
  await writeFile(path, before.replace('/echo', '/headers'));
  await expect(address(page)).toContainText('/headers');
  await expect(composer(page)).toContainText('gốc của tôi');
  await expect(page.getByText('Reconnect to apply what you just changed')).toBeVisible();
  await expect(status(page)).toContainText('Connected');

  await writeFile(path, before.replace('/echo', '/headers').replace('gốc', 'của file'));
  await page.getByRole('button', { name: 'Compare and choose' }).click();
  const dialog = page.getByRole('dialog', { name: /changed outside the app/ });
  await expect(dialog).toContainText('Changed on both sides');
  await dialog.getByRole('button', { name: 'Keep mine' }).click();
  await expect.poll(() => readFile(path, 'utf8')).toContain('gốc của tôi');
  expect(sockets.visits).toHaveLength(1);
});

test('large text in a narrow window: saved messages and the editor do not overlap', async ({
  openApp,
  workspace,
  sockets,
  page,
}) => {
  const message = { type: 'text' as const, text: 'giá' };
  const saved = { id: 'a', name: 'Đăng ký kênh giá', ...message };
  await fill(workspace, { 'Vọng lại': { url: `${sockets.url}/echo`, messages: [saved] } });
  const settings = await workspace.call('settings.get', {});
  await workspace.call('settings.set', { settings: { ...settings, zoom: 150 } });
  await page.setViewportSize({ width: 1280, height: 800 });
  await openApp();
  await openSocket(page, 'Vọng lại');
  const button = page.getByRole('button', { name: /^Đăng ký kênh giá/ });
  await expect(button).toBeInViewport();
  // Wide enough the two parts stand side by side, otherwise stacked; either way they must not overlap.
  const [kept, editor] = [await button.boundingBox(), await composer(page).boundingBox()];
  if (!kept || !editor) throw new Error('no saved message or editor yet');
  const isAbove = kept.y + kept.height <= editor.y;
  const isBeside = kept.x + kept.width <= editor.x;
  expect(isAbove || isBeside).toBe(true);
});

test('a self-signed certificate is said clearly, with skipping the check and reconnecting at once', async ({
  openApp,
  workspace,
  sockets,
  bridge,
}) => {
  const secure = await startSelfSigned(bridge.folder, {
    sockets: Number(new URL(sockets.url).port),
  });
  await fill(workspace, { 'Vọng lại': { url: `${secure.url.replace('https', 'wss')}/echo` } });
  const page = await openApp();
  await openSocket(page, 'Vọng lại');
  await shown(page, 'Connect').click();
  await expect(status(page)).toContainText("Couldn't connect");
  expect(sockets.visits).toHaveLength(0);
  await shown(page, 'Skip certificate verification for this connection and reconnect').click();
  await expect(status(page)).toContainText('Connected');
  await composer(page).click();
  await page.keyboard.type('qua TLS');
  await page.keyboard.press('Meta+Enter');
  await expect(messages(page).getByRole('option').first()).toContainText('qua TLS');
  secure.stop();
});

test('a server not answering the close says it is disconnecting, then disconnects anyway', async ({
  openApp,
  workspace,
  sockets,
}) => {
  await fill(workspace, { Lì: { url: `${sockets.url}/stubborn` } });
  const page = await openApp();
  await openSocket(page, 'Lì');
  await shown(page, 'Connect').click();
  await expect(status(page)).toContainText('Connected');
  await shown(page, 'Disconnect').click();
  await expect(status(page)).toContainText('Disconnecting…');
  await expect(status(page)).toContainText('Disconnected', { timeout: 10_000 });
});

test('a prompt in the address is only asked on connecting; later messages reuse the answer', async ({
  openApp,
  workspace,
  sockets,
}) => {
  const message = { type: 'text' as const, text: 'mã {{?Mã}}' };
  await fill(workspace, { 'Vọng lại': { url: `${sockets.url}/echo?ma={{?Mã}}`, message } });
  const page = await openApp();
  await openSocket(page, 'Vọng lại');
  await shown(page, 'Connect and send').click();
  await page.getByRole('dialog').getByRole('textbox').fill('12');
  await page.keyboard.press('Enter');
  await expect(messages(page).getByRole('option').first()).toContainText('mã 12');
  await shown(page, 'Send').click();
  await expect(messages(page).getByRole('option')).toHaveCount(5);
  await expect(page.getByRole('dialog')).toHaveCount(0);
});

test('secret variables in the address are masked everywhere the address shows', async ({
  openApp,
  workspace,
  sockets,
}) => {
  const token = ['ma', 'vao', 'cua', '9753'].join('-');
  const collection = await fill(workspace, {
    'Vọng lại': { url: `${sockets.url}/echo?token={{token}}` },
  });
  await workspace.call('variables.set', {
    scope: collection,
    name: 'token',
    value: token,
    secret: true,
  });
  const page = await openApp();
  await openSocket(page, 'Vọng lại');
  await shown(page, 'Connect').click();
  await expect(status(page)).toContainText('/echo?token=****');
  await expect(messages(page)).toContainText('/echo?token=****');
  await page.getByRole('tab', { name: 'Handshake' }).click();
  await expect(page.locator('body')).not.toContainText(token);
});

test('vault values only reach allowed hosts and are in no file', async ({
  openApp,
  workspace,
  sockets,
  bridge,
}) => {
  const secret = ['khoa', 'trong', 'ket', '8642'].join('-');
  await bridge.call('vault.add', { name: 'khoa', value: secret, domains: ['example.com'] });
  await fill(workspace, {
    'Vọng lại': { url: `${sockets.url}/echo`, message: { type: 'text', text: '{{vault:khoa}}' } },
  });
  const page = await openApp();
  await openSocket(page, 'Vọng lại');
  await shown(page, 'Connect and send').click();
  await expect(
    page.getByText('Not sent. The vault value khoa is not allowed to reach'),
  ).toBeVisible();
  await expect(messages(page)).not.toContainText(secret);
  await shown(page, 'Allow this host and send').click();
  await expect(messages(page).getByRole('option')).toHaveCount(3);
  await messages(page).getByRole('option').first().click();
  await expect(page.locator('body')).not.toContainText(secret);
  for (const folder of [workspace.path, join(bridge.folder, 'data')]) {
    for (const name of await readdir(folder, { recursive: true })) {
      const bytes = await readFile(join(folder, name)).catch(() => null);
      expect(bytes?.includes(secret) ?? false, name).toBe(false);
    }
  }
});

test('flooded with 120,000 messages the window still responds, keeps the newest 100,000 and finds the wanted one', async ({
  openApp,
  workspace,
  sockets,
  bridge,
}) => {
  test.setTimeout(180_000);
  await fill(workspace, {
    'Dồn dập': { url: `${sockets.url}/flood?n=120000&size=64&needle=115000` },
  });
  const page = await openApp();
  await openSocket(page, 'Dồn dập');
  const memory = () => {
    const list = execFileSync('ps', ['-axo', 'rss=,command=']).toString().split('\n');
    const own = list.find((line) => line.includes(`--data ${join(bridge.folder, 'data')}`));
    return Math.round(Number.parseInt(own ?? '0', 10) / 1024);
  };
  const before = memory();
  const start = Date.now();
  await shown(page, 'Connect').click();

  // Changing section during a flood must still respond at once.
  const worst: number[] = [];
  const count = page.getByText(/^[\d,]+ messages$/);
  while (!(await count.textContent().catch(() => ''))?.startsWith('100,000')) {
    const asked = Date.now();
    await page.getByRole('tab', { name: 'Handshake' }).click();
    await page.getByRole('tab', { name: 'Messages' }).click();
    worst.push(Date.now() - asked);
    if (Date.now() - start > 120_000) break;
  }
  await expect(page.getByText('Dropped the 20,001 oldest messages to make room')).toBeVisible({
    timeout: 60_000,
  });
  process.stdout.write(
    `120.000 tin in ${Date.now() - start} ms, lần đổi mục chậm nhất ${Math.max(0, ...worst)} ms, ` +
      `bộ nhớ phần ruột ${before} MB rồi ${memory()} MB\n`,
  );

  const list = messages(page);
  await list.evaluate((element) => {
    element.scrollTop = element.scrollHeight / 2;
  });
  const top = list.getByRole('option').nth(12);
  // Waits for a row in the middle: right after scrolling the list still has the last rows.
  await expect(top).toHaveText(/tin [67]\d{4}/);
  const kept = await top.textContent();
  await composer(page).click();
  await page.keyboard.type('thêm một tin');
  await page.keyboard.press('Meta+Enter');
  await expect(page.getByText('1 new')).toBeVisible();
  await expect(list.getByRole('option').filter({ hasText: kept ?? '' })).toHaveCount(1);

  const searched = Date.now();
  await page.getByRole('searchbox', { name: 'Search messages' }).fill('đà lạt');
  await expect(page.getByText('1 matching')).toBeVisible({ timeout: 20_000 });
  process.stdout.write(`search in 100,000 messages took ${Date.now() - searched} ms\n`);
  await expect(list.getByRole('option')).toContainText('tin 115000 Đà Lạt mùa thu');
});

test('ping, close with code and reason, save a binary message to file byte for byte', async ({
  openApp,
  workspace,
  sockets,
  bridge,
}) => {
  const bytes = Buffer.from([0, 1, 2, 253, 254, 255]);
  await fill(workspace, {
    'Vọng lại': {
      url: `${sockets.url}/echo`,
      message: { type: 'base64', text: bytes.toString('base64') },
    },
  });
  const page = await openApp();
  await openSocket(page, 'Vọng lại');
  await shown(page, 'Connect and send').click();
  const rows = messages(page).getByRole('option');
  await expect(rows).toHaveCount(3);
  await rows.first().click();
  const detail = page.getByRole('region', { name: 'Message details' });
  await expect(detail).toContainText('00 01 02 fd fe ff');
  await detail.getByRole('button', { name: 'Save to file…' }).click();
  const path = join(bridge.folder, 'tin.bin');
  const field = page.getByRole('textbox', { name: 'Full path' });
  await expect(field).toBeFocused();
  await field.fill(path);
  await page.keyboard.press('Enter');
  await expect.poll(() => readFile(path).catch(() => null)).toEqual(bytes);

  await page.getByRole('button', { name: 'More connection actions' }).click();
  await page.getByRole('menuitem', { name: 'Send ping' }).click();
  await expect(rows.first()).toContainText(/Ping.*the server replied after [\d,]+ ms/);

  await page.getByRole('button', { name: 'More connection actions' }).click();
  await page.getByRole('menuitem', { name: 'Disconnect with a code…' }).click();
  const dialog = page.getByRole('dialog');
  await expect(dialog.locator(':focus')).toHaveCount(1);
  await dialog.getByRole('textbox', { name: 'Close code' }).fill('3001');
  await dialog.getByRole('textbox', { name: 'Reason, optional' }).fill('thử xong');
  await page.keyboard.press('Enter');
  await expect.poll(() => sockets.visits[0]?.closedWith).toBe(3001);
  await expect(status(page)).toContainText('Disconnected');
});

test('compose, save a message, rename, send and connect all by keyboard, in a narrow window too', async ({
  page,
  openApp,
  workspace,
  sockets,
}) => {
  await page.setViewportSize({ width: 880, height: 700 });
  await fill(workspace, { 'Vọng lại': { url: `${sockets.url}/echo` } });
  await openApp();
  await openSocket(page, 'Vọng lại');
  await composer(page).focus();
  await page.keyboard.type('một');
  await page.keyboard.press('Meta+Enter');
  await expect(status(page)).toContainText('Connected');
  await page.keyboard.press('Meta+Enter');
  await expect(messages(page).getByRole('option')).toHaveCount(3);

  await page.keyboard.press('Meta+k');
  await page.keyboard.type('Save the message being written');
  await page.keyboard.press('Enter');
  const name = page.getByRole('textbox', { name: 'New name' }).and(page.locator(':focus'));
  await expect(name).toHaveValue('một');
  await page.keyboard.type('Chào');
  await page.keyboard.press('Enter');
  const saved = page.getByRole('button', { name: /^Chào/ });
  await saved.focus();
  await page.keyboard.press('F2');
  await page.keyboard.type('Chào hỏi');
  await page.keyboard.press('Enter');
  await shown(page, 'Send message Chào hỏi').focus();
  await page.keyboard.press('Enter');
  await expect(messages(page).getByRole('option')).toHaveCount(5);
  await shown(page, 'More actions for message Chào hỏi').focus();
  await page.keyboard.press('Enter');
  await page.getByRole('menuitem', { name: 'Delete message' }).click();
  await expect(saved).toHaveCount(0);
  await page.getByRole('button', { name: 'Undo' }).click();
  await expect(saved).toHaveCount(1);

  await composer(page).focus();
  await page.keyboard.type(' nữa');
  await shown(page, 'Save as new message').click();
  await expect(name).toBeVisible();
  await page.keyboard.type('Đứng đầu');
  await page.keyboard.press('Enter');
  const rows = page.getByRole('region', { name: 'Saved messages' }).getByRole('listitem');
  await expect(rows).toContainText([/^Chào hỏi/, /^Đứng đầu/]);
  const from = await rows.last().locator('span[aria-hidden]').first().boundingBox();
  const to = await rows.first().boundingBox();
  if (!from || !to) throw new Error('no saved message row');
  await page.mouse.move(from.x + from.width / 2, from.y + from.height / 2);
  await page.mouse.down();
  await page.mouse.move(from.x + from.width / 2, to.y + 2, { steps: 5 });
  await page.mouse.up();
  await expect(rows).toContainText([/^Đứng đầu/, /^Chào hỏi/]);

  await page.keyboard.press('Meta+.');
  await expect(status(page)).toContainText('Disconnected');
  await composer(page).focus();
  await page.keyboard.press('Meta+a');
  await page.keyboard.type('{{pho');
  await expect(page.getByRole('option', { name: /phong/ })).toBeVisible();
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(880);
});
