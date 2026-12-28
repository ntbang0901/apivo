import type { Page } from '@playwright/test';
import { blankCollection, blankEnvironment, blankRequest } from '../../src/state/blank';
import { socket } from '../kinds';
import { test as base, expect, type TestWorkspace } from './app';
import { type SocketServer, startSocketServer } from './socketServer';

const test = base.extend<{ sockets: SocketServer }>({
  // biome-ignore lint/correctness/noEmptyPattern: Playwright requires an object as the first argument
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

test('real environment: a read-only request that sends a POST along still asks and names it', async ({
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

  await page.getByRole('button', { name: 'Send', exact: true }).click();
  const dialog = page.getByRole('dialog', { name: 'Send GET in Production?' });
  await expect(dialog).toContainText('send POST Sign in');
  await dialog.getByRole('button', { name: 'Cancel', exact: true }).click();
  expect(server.received).toHaveLength(0);

  await page.getByRole('button', { name: 'Send', exact: true }).click();
  await dialog.getByRole('button', { name: 'Send anyway' }).click();
  await expect.poll(() => server.received.map((one) => one.method)).toEqual(['POST', 'GET']);
});

test('real environment: a WebSocket asks once per connection, before the first message', async ({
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
  const list = page.getByRole('listbox', { name: 'Messages' }).filter({ visible: true });
  const composer = page.getByRole('textbox', { name: 'Message content' }).filter({ visible: true });
  const dialog = page.getByRole('dialog', { name: 'Send a message in Production?' });
  const write = async (text: string) => {
    await composer.click();
    await page.keyboard.press('Meta+a');
    await page.keyboard.type(text);
    await page.keyboard.press('Meta+Enter');
  };

  await page.keyboard.press('Meta+Enter');
  await expect(status).toContainText('Connected');
  await expect(dialog).toHaveCount(0);

  await write('one');
  await dialog.getByRole('button', { name: 'Cancel', exact: true }).click();
  await expect(list.getByRole('option').filter({ hasText: 'one' })).toHaveCount(0);
  await write('one');
  await dialog.getByRole('button', { name: 'Send anyway' }).click();
  await expect(list.getByRole('option').filter({ hasText: 'one' }).first()).toBeVisible();

  await write('two');
  await expect(list.getByRole('option').filter({ hasText: 'two' }).first()).toBeVisible();
  await expect(dialog).toHaveCount(0);

  // Disconnecting and connecting again is another connection.
  await page
    .getByRole('button', { name: 'Disconnect', exact: true })
    .filter({ visible: true })
    .click();
  await expect(status).not.toContainText('Connected');
  await page.getByRole('button', { name: 'Connect and send' }).filter({ visible: true }).click();
  await expect(dialog).toBeVisible();
});
