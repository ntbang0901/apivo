import { type AddressInfo, createServer } from 'node:net';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import { expect, test } from './app';
import { openSaved } from './grpcPage';
import { startGrpc } from './grpcServer';

const button = (page: Page, name: string | RegExp) =>
  page.getByRole('button', { name, exact: true }).filter({ visible: true });

test('a server accepting and staying silent: calling without a definition can still be cancelled at once', async ({
  openApp,
  workspace,
}) => {
  const mute = createServer((socket) => socket.on('error', () => {}));
  await new Promise<void>((done) => mute.listen(0, '127.0.0.1', done));
  const url = `127.0.0.1:${(mute.address() as AddressInfo).port}`;
  const change = { name: 'Im lặng', url, method: 'shop.v1.Orders/Echo' };
  const page = await openSaved({ workspace, openApp }, change);
  await button(page, 'Invoke').click();
  await button(page, /^Cancel/).click();
  await expect(page.getByText('Canceled while waiting for the server')).toBeVisible();
  await expect(button(page, 'Invoke')).toBeVisible();
  mute.close();
});

test('reloading or switching workspace with an open stream, the server sees it cancelled', async ({
  openApp,
  workspace,
  bridge,
}) => {
  await bridge.call('workspace.create', { path: join(bridge.folder, 'rieng'), name: 'Việc riêng' });
  const server = await startGrpc();
  const change = { name: 'Trò chuyện', url: server.host, method: 'shop.v1.Orders/Chat' };
  const page = await openSaved({ workspace, openApp }, change);
  const cancelled = () => server.of('Chat').map((call) => call.cancelled);
  await button(page, 'Invoke').click();
  await expect(button(page, 'Send message')).toBeVisible();
  await page.reload();
  await expect.poll(cancelled).toEqual([true]);

  await button(page, 'Invoke').click();
  await expect(button(page, 'Send message')).toBeVisible();
  const switchTo = async (name: string) => {
    await page.getByRole('button', { name: /^Switch workspace/ }).click();
    await page.getByRole('combobox', { name: 'Find a workspace' }).fill(name);
    await page.keyboard.press('Enter');
    await expect(
      page.getByRole('button', { name: `Switch workspace, ${name} is open` }),
    ).toBeVisible();
  };
  await switchTo('Việc riêng');
  await expect.poll(cancelled).toEqual([true, true]);
  await switchTo('Cửa hàng sách');
  await expect(button(page, 'Invoke')).toBeVisible();
  await expect(page.getByRole('button', { name: 'Status code' })).toHaveText('1 CANCELLED');
  server.stop();
});
