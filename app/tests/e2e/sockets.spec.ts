import { readdir, readFile } from 'node:fs/promises';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import type { WebSocketDoc } from '../../src/engine/api';
import { blankCollection } from '../../src/state/blank';
import { socket } from '../kinds';
import { test as base, expect, type TestWorkspace } from './app';
import { type SocketServer, startSocketServer } from './socketServer';

const test = base.extend<{ sockets: SocketServer }>({
  // biome-ignore lint/correctness/noEmptyPattern: Playwright đòi tham số đầu phải là một object
  sockets: async ({}, use) => {
    const sockets = await startSocketServer();
    await use(sockets);
    await sockets.stop();
  },
});

const address = (page: Page) =>
  page.getByRole('combobox', { name: 'Địa chỉ' }).filter({ visible: true });
const messages = (page: Page) =>
  page.getByRole('listbox', { name: 'Các tin' }).filter({ visible: true });
const status = (page: Page) =>
  page.locator('[role="status"][data-state]').filter({ visible: true });
const composer = (page: Page) =>
  page.getByRole('textbox', { name: 'Nội dung tin' }).filter({ visible: true });
const shown = (page: Page, name: string) =>
  page.getByRole('button', { name, exact: true }).filter({ visible: true });

/** Một collection chứa các WebSocket, mỗi cái tên theo đường dẫn nó gọi. */
async function fill(workspace: TestWorkspace, list: Record<string, Partial<WebSocketDoc>>) {
  const collection = await workspace.add({
    kind: 'collection',
    ...blankCollection('Kết nối'),
    variables: [{ name: 'phong', value: 'kho', enabled: true, secret: false, description: '' }],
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
    page.getByRole('textbox', { name: 'Tên mục' }).filter({ visible: true }),
  ).toHaveValue(name);
}

test('dán địa chỉ, nối, gửi tin có biến, lưu, mở lại app vẫn nối được', async ({
  openApp,
  workspace,
  sockets,
}) => {
  await fill(workspace, {});
  const page = await openApp();
  await page.keyboard.press('Meta+k');
  await page.keyboard.type(`${sockets.url}/echo`);
  await expect(page.getByRole('option', { selected: true })).toHaveText(
    `Tạo WebSocket ${sockets.url}/echo`,
  );
  await page.keyboard.press('Enter');
  await expect(address(page)).toContainText('/echo');

  await page.keyboard.press('Meta+Enter');
  await expect(status(page)).toContainText('Đã nối');
  await composer(page).click();
  await page.keyboard.type('chào {{$guid}}');
  await page.keyboard.press('Meta+Enter');
  await expect(messages(page).getByRole('option')).toHaveCount(3);
  await expect(messages(page).getByRole('option').first()).toContainText(/chào [0-9a-f]{8}-/);
  await expect(composer(page)).toContainText('{{$guid}}');

  await page.keyboard.press('Meta+s');
  const dialog = page.getByRole('dialog', { name: 'Lưu mục' });
  await expect(dialog.getByRole('textbox', { name: 'Tên' })).toBeFocused();
  await page.keyboard.type('Vọng lại');
  await dialog.getByRole('button', { name: 'Collection mới' }).click();
  await page.keyboard.type('Kênh mới');
  await page.keyboard.press('Enter');
  await dialog.getByRole('button', { name: 'Lưu', exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect(page.getByRole('treeitem', { name: /Kênh mới/ })).toBeVisible();
  // Lưu xong thì tab mang ID của file, phiên đang nối phải đi theo.
  await expect(status(page)).toContainText('Đã nối');
  await expect(messages(page).getByRole('option')).toHaveCount(3);
  await shown(page, 'Ngắt').click();
  await expect(shown(page, 'Nối')).toBeVisible();

  const again = await openApp();
  await expect(address(again)).toContainText('/echo');
  await expect(composer(again)).toContainText('{{$guid}}');
  await again.keyboard.press('Meta+Enter');
  await expect(status(again)).toContainText('Đã nối');
  await expect.poll(() => sockets.visits.length).toBe(2);
});

test('bắt tay mang token thừa hưởng, header đã gõ, cookie và subprotocol', async ({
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
  await expect(page.getByText('nên dòng này không được gửi')).toBeVisible();
  await shown(page, 'Nối').click();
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

test('server từ chối, im lặng hay chuyển hướng đều nói đúng chuyện đã xảy ra', async ({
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
  await shown(page, 'Nối').click();
  await expect(status(page)).toContainText('server trả 403');
  await expect(said('Server không cho nối (403). Kiểm tra mục Xác thực')).toBeVisible();
  await expect(said('thiếu quyền xem giá')).toBeVisible();

  await openSocket(page, 'Im lặng');
  await shown(page, 'Nối').click();
  await expect(said('Server im lặng quá 700 mili giây')).toBeVisible();

  await openSocket(page, 'Chờ mãi');
  await shown(page, 'Nối').click();
  await expect(status(page)).toContainText('Đang nối…');
  await page.waitForTimeout(1500);
  await expect(status(page)).toContainText('Đang nối…');
  await page.keyboard.press('Meta+.');
  await expect(status(page)).toContainText('Đã thôi nối');

  await openSocket(page, 'Chuyển hướng');
  await shown(page, 'Nối').click();
  await expect(status(page)).toContainText('Đã nối');

  await openSocket(page, 'Không theo');
  await shown(page, 'Nối').click();
  await expect(said('Server trả 302 chuyển sang /echo')).toBeVisible();
});

test('đứt thì nối lại đúng số lần, bấm Thôi là dừng, đóng bình thường thì không nối lại', async ({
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
  await shown(page, 'Nối').click();
  await expect.poll(() => visits('/cut'), { timeout: 10_000 }).toBe(3);
  await expect(status(page)).toContainText('Mất kết nối');
  await page.waitForTimeout(700);
  expect(visits('/cut')).toBe(3);

  await openSocket(page, 'Đợi lâu');
  await shown(page, 'Nối').click();
  await expect(status(page)).toContainText('lần 1 trong 2');
  await status(page).getByRole('button', { name: 'Thôi' }).click();
  await expect(status(page)).toContainText('Đã ngắt');
  expect(visits('/cut')).toBe(4);

  await openSocket(page, 'Chào rồi đi');
  await shown(page, 'Nối').click();
  await expect(status(page)).toContainText('Server đóng kết nối: 1000, xong việc');
  await expect(status(page)).toContainText('Đóng bình thường');
  await page.waitForTimeout(700);
  expect(visits('/close')).toBe(1);
});

test('tin nhị phân, tin rỗng, tin 5 MB và chữ sai UTF-8', async ({
  openApp,
  workspace,
  sockets,
}) => {
  await fill(workspace, { 'Đủ kiểu': { url: `${sockets.url}/odd` } });
  const page = await openApp();
  await openSocket(page, 'Đủ kiểu');
  await shown(page, 'Nối').click();
  await expect(status(page)).toContainText('UTF-8', { timeout: 20_000 });
  const rows = messages(page).getByRole('option');
  await expect(rows.filter({ hasText: '6 B' })).toHaveCount(1);
  await rows.filter({ hasText: '6 B' }).click();
  const detail = page.getByRole('region', { name: 'Chi tiết tin' });
  await expect(detail).toContainText('ff');
  await rows.filter({ hasText: /4,77 MB/ }).click();
  await expect(detail).toContainText('"dài"');
  await expect(shown(page, 'Nối')).toBeVisible();
});

test('đóng tab, đổi workspace thì ngắt; tải lại trang thì phiên còn nguyên', async ({
  openApp,
  workspace,
  sockets,
}) => {
  await fill(workspace, { 'Vọng lại': { url: `${sockets.url}/echo` } });
  const page = await openApp();
  await openSocket(page, 'Vọng lại');
  await shown(page, 'Nối').click();
  await expect(status(page)).toContainText('Đã nối');
  await expect(page.getByRole('img', { name: 'Đang nối' })).toBeVisible();

  await page.reload();
  await expect(status(page)).toContainText('Đã nối');
  await composer(page).click();
  await page.keyboard.type('còn đó');
  await page.keyboard.press('Meta+Enter');
  await expect(messages(page).getByRole('option').first()).toContainText('còn đó');
  expect(sockets.visits).toHaveLength(1);

  await page.keyboard.press('Meta+w');
  await page.getByRole('button', { name: 'Không lưu' }).click();
  await expect.poll(() => sockets.visits[0]?.closedWith).toBe(1000);
});

test('giá trị trong két chỉ tới máy được phép, và không nằm ở file nào', async ({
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
  await shown(page, 'Nối rồi gửi').click();
  await expect(
    page.getByText('Chưa gửi. Giá trị khoa trong két không được phép tới'),
  ).toBeVisible();
  await expect(messages(page)).not.toContainText(secret);
  await shown(page, 'Cho phép máy này rồi gửi').click();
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
