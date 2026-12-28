import type { Page } from '@playwright/test';
import { blankCollection, blankEnvironment, blankRequest } from '../../src/state/blank';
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

async function inProduction(workspace: TestWorkspace): Promise<void> {
  const production = await workspace.add({
    kind: 'environment',
    ...blankEnvironment('Production'),
    careful: true,
    confirmChanges: true,
  });
  await workspace.call('state.set', { key: 'environment', value: production });
}

async function openInTree(page: Page, collection: string, name: string): Promise<void> {
  const top = page.getByRole('treeitem', { name: new RegExp(`^${collection}`) });
  if ((await top.getAttribute('aria-expanded')) !== 'true') await top.click();
  await page.getByRole('treeitem', { name: new RegExp(name) }).dblclick();
}

test('môi trường thật: request chỉ đọc mà gửi kèm một POST thì vẫn hỏi và kể tên', async ({
  openApp,
  workspace,
  server,
}) => {
  await inProduction(workspace);
  const shop = await workspace.add({ kind: 'collection', ...blankCollection('Shop') });
  const login = blankRequest({ name: 'Sign in', method: 'POST', url: `${server.url}/login` });
  await workspace.add({ kind: 'request', ...login }, { parent: shop });
  const look = blankRequest({
    name: 'Look',
    url: `${server.url}/look?t={{$response('Sign in', '$.token', 'auto')}}`,
  });
  await workspace.add({ kind: 'request', ...look }, { parent: shop });
  const page = await openApp();
  await openInTree(page, 'Shop', 'Look');

  await page.getByRole('button', { name: 'Gửi', exact: true }).click();
  const dialog = page.getByRole('dialog', { name: 'Gửi GET trong Production?' });
  await expect(dialog).toContainText('tự gửi kèm POST Sign in');
  await dialog.getByRole('button', { name: 'Hủy' }).click();
  expect(server.received).toHaveLength(0);

  await page.getByRole('button', { name: 'Gửi', exact: true }).click();
  await dialog.getByRole('button', { name: 'Vẫn gửi' }).click();
  await expect.poll(() => server.received.map((one) => one.method)).toEqual(['POST', 'GET']);
});

test('môi trường thật: WebSocket hỏi một lần cho mỗi lần nối, trước tin đầu tiên', async ({
  openApp,
  workspace,
  sockets,
}) => {
  await inProduction(workspace);
  const channels = await workspace.add({ kind: 'collection', ...blankCollection('Channels') });
  const echo = socket({ name: 'Echo', url: `${sockets.url}/echo` });
  await workspace.add(echo, { parent: channels });
  const page = await openApp();
  await openInTree(page, 'Channels', 'Echo');
  const status = page.locator('[role="status"][data-state]').filter({ visible: true });
  const list = page.getByRole('listbox', { name: 'Các tin' }).filter({ visible: true });
  const composer = page.getByRole('textbox', { name: 'Nội dung tin' }).filter({ visible: true });
  const dialog = page.getByRole('dialog', { name: 'Gửi tin trong Production?' });
  const write = async (text: string) => {
    await composer.click();
    await page.keyboard.press('Meta+a');
    await page.keyboard.type(text);
    await page.keyboard.press('Meta+Enter');
  };

  await page.keyboard.press('Meta+Enter');
  await expect(status).toContainText('Đã nối');
  await expect(dialog).toHaveCount(0);

  await write('one');
  await dialog.getByRole('button', { name: 'Hủy' }).click();
  await expect(list.getByRole('option').filter({ hasText: 'one' })).toHaveCount(0);
  await write('one');
  await dialog.getByRole('button', { name: 'Vẫn gửi' }).click();
  await expect(list.getByRole('option').filter({ hasText: 'one' }).first()).toBeVisible();

  await write('two');
  await expect(list.getByRole('option').filter({ hasText: 'two' }).first()).toBeVisible();
  await expect(dialog).toHaveCount(0);

  // Ngắt rồi nối lại là một lần nối khác.
  await page.getByRole('button', { name: 'Ngắt', exact: true }).filter({ visible: true }).click();
  await expect(status).not.toContainText('Đã nối');
  await page.getByRole('button', { name: 'Nối rồi gửi' }).filter({ visible: true }).click();
  await expect(dialog).toBeVisible();
});
