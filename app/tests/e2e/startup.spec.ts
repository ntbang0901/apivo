import { execFile } from 'node:child_process';
import { rm, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import { promisify } from 'node:util';
import type { Page } from '@playwright/test';
import { expect, test } from './app';
import type { Bridge } from './bridge';

const run = promisify(execFile);

/**
 * Một workspace mà đọc mãi không xong, như ổ mạng đang ngủ: file biến toàn cục là một ống chưa có ai
 * ghi vào.
 */
async function stuckWorkspace(bridge: Bridge) {
  const path = join(bridge.folder, 'o-mang');
  const { id } = await bridge.call('workspace.create', { path, name: 'Ổ mạng' });
  await bridge.call('workspace.close', {}, id);
  const globals = join(path, 'globals.yaml');
  await rm(globals, { force: true });
  await run('mkfifo', [globals]);
  await bridge.call('state.set', { key: 'lastWorkspace', value: path, app: true });
  return { answer: () => writeFile(globals, 'variables: []\n') };
}

const boot = (page: Page) => page.locator('#boot');
const background = (page: Page) =>
  page.evaluate(() => getComputedStyle(document.documentElement).backgroundColor);

test('mở lâu thì thấy màn khởi động đúng nền tối, nói đang mở gì và có lối ra', async ({
  bridge,
  page,
  workspace,
}) => {
  test.skip(process.platform === 'win32', 'cần mkfifo');
  test.setTimeout(60_000);
  await bridge.call('settings.change', { change: { theme: 'dark' } });
  const stuck = await stuckWorkspace(bridge);
  await page.goto(bridge.url);
  await expect(boot(page)).toBeVisible();
  // Mở lâu thì tên đã biến thành dấu, và trình đọc màn hình chỉ nghe tên đúng một lần.
  await expect(boot(page).locator('[data-part="landed"]')).toHaveAttribute('display', 'inline');
  await expect(page.getByRole('img', { name: 'apivo' })).toHaveCount(1);
  await expect(page.getByRole('status').filter({ hasText: 'Opening o-mang…' })).toBeVisible();
  // Cài đặt đọc được sau khi trang chạy, nên lần tải sau nền tối có ngay từ lần vẽ đầu.
  await page.reload();
  await expect.poll(() => background(page)).toBe('rgb(38, 38, 38)');
  expect(await page.evaluate(() => document.documentElement.dataset.theme)).toBe('ember-dark');

  const leave = page.getByRole('button', { name: 'Open another workspace' });
  await leave.click({ timeout: 15_000 });
  await expect(boot(page)).toHaveCount(0);
  await page.getByRole('button', { name: /^Cửa hàng sách/ }).click();
  await expect(page.getByRole('contentinfo')).toBeVisible();
  const switcher = page.getByRole('button', { name: /^Switch workspace, / });
  await expect(switcher).toHaveAccessibleName('Switch workspace, Cửa hàng sách is open');

  // Câu trả lời tới muộn không được kéo người dùng khỏi chỗ đang làm.
  await stuck.answer();
  await page.waitForTimeout(500);
  await expect(switcher).toHaveAccessibleName('Switch workspace, Cửa hàng sách is open');
  expect(workspace.id).toBeTruthy();
});

test('phần ruột hỏng thì có câu lỗi và thử lại được', async ({ bridge, page, workspace }) => {
  await page.route('**/rpc', (route) => route.abort());
  await page.goto(bridge.url);
  await expect(page.getByText("The app couldn't start")).toBeVisible();
  await expect(boot(page)).toHaveCount(0);
  await page.unroute('**/rpc');
  await page.getByRole('button', { name: 'Try again' }).click();
  await expect(page.getByRole('contentinfo')).toBeVisible();
  expect(workspace.id).toBeTruthy();
});
