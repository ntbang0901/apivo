import { readFile } from 'node:fs/promises';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import { expect, test } from './app';
import type { Bridge } from './bridge';
import { fillSample } from './sample';

const logOf = (bridge: Bridge) => readFile(join(bridge.folder, 'data/logs/s1post.log'), 'utf8');

async function run(page: Page, command: string): Promise<void> {
  await page.keyboard.press('ControlOrMeta+Shift+P');
  const search = page.getByRole('dialog', { name: 'Quick search' }).getByRole('combobox');
  await search.fill(`> ${command}`);
  await page.keyboard.press('Enter');
}

test('một khung hỏng thì chỉ khung đó báo lỗi, tải lại cửa sổ là dùng tiếp được', async ({
  openApp,
  workspace,
  server,
  bridge,
}) => {
  await fillSample(workspace, server.url);
  const page = await openApp();
  await page.route('**/rpc', async (route) => {
    const { method } = route.request().postDataJSON();
    if (method === 'history.list') await route.fulfill({ json: { ok: [{ id: 'hỏng' }] } });
    else await route.continue();
  });
  await page.keyboard.press('Meta+Shift+y');
  await expect(page.getByText('This part ran into an error')).toBeVisible();
  await expect.poll(() => logOf(bridge)).toContain('screen crashed at sidebar:history');

  // Phần soạn request vẫn dùng được như thường.
  await page.keyboard.press('Meta+t');
  await page.keyboard.type(`${server.url}/echo`);
  await page.keyboard.press('Enter');
  await expect(page.getByText('200 OK', { exact: true })).toBeVisible();

  await page.unroute('**/rpc');
  await page.getByRole('button', { name: 'Tải lại cửa sổ' }).click();
  await expect(page.getByRole('listbox', { name: 'Sends', exact: true })).toBeVisible();
  await expect(page.getByText('This part ran into an error')).toBeHidden();
});

test('lỗi không ai đón được báo ra màn hình, và nhật ký không giữ chữ của người dùng', async ({
  openApp,
  bridge,
}) => {
  const page = await openApp();
  await page.evaluate(() => {
    setTimeout(() => JSON.parse('mat-khau-cua-toi'));
  });
  await expect(page.getByText('The app ran into an error').first()).toBeVisible();
  await expect.poll(() => logOf(bridge)).toContain('SyntaxError');
  expect(await logOf(bridge)).not.toContain('mat-khau');
  // Lời báo lỗi được đọc riêng cho người dùng trình đọc màn hình, nên nút này không tìm được theo vai.
  await page.getByText('Show log', { exact: true }).click();
  await expect(page.getByText(join(bridge.folder, 'data/logs/s1post.log')).first()).toBeVisible();
});

test('tải lại cửa sổ ngay khi vừa gõ thì chữ vẫn còn', async ({ openApp }) => {
  const page = await openApp();
  const address = page.getByRole('combobox', { name: 'URL' }).filter({ visible: true });
  await page.keyboard.press('Meta+t');
  await expect(address).toBeFocused();
  await page.keyboard.type('https://a.test/vua-go');
  const loaded = page.waitForEvent('load');
  await run(page, 'Tải lại cửa sổ');
  await loaded;
  await expect(address).toHaveText('https://a.test/vua-go');
});
