import { mkdtemp, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import { expect, test } from './app';
import { startBridge } from './bridge';

const intro = (page: Page, name: RegExp | string) => page.getByRole('dialog', { name });
const hello = (page: Page) => intro(page, /^Welcome to/);
/** Hộp thoại đang mở. Lời mời dạo ở góc màn hình cũng mang vai `dialog` nên không đếm theo vai. */
const opened = (page: Page) => page.locator('[data-dialog]');
const skip = (page: Page) => page.getByRole('button', { name: 'Skip' });
const quick = (page: Page) => page.getByRole('textbox', { name: 'Paste a URL or a cURL command' });
const switcher = (page: Page) => page.getByRole('button', { name: /^Switch workspace, / });

test.describe('máy mới', () => {
  test.use({ firstRun: true });

  test('đi hết bằng bàn phím: đổi tiếng và nền, rồi gửi request đầu tiên không cần mạng', async ({
    bridge,
    page,
  }) => {
    await page.goto(bridge.url);
    await expect(hello(page)).toBeVisible();
    await page.getByRole('radio', { name: 'English' }).click();
    await expect(intro(page, /^Welcome to/)).toBeVisible();
    // Đổi ngôn ngữ vẽ lại cả trang, con trỏ vẫn phải ở lại chỗ vừa chọn.
    await expect(page.getByRole('radio', { name: 'English' })).toBeFocused();
    await page.getByRole('radio', { name: 'Dark' }).click();
    await expect
      .poll(() => page.evaluate(() => document.documentElement.dataset.theme))
      .toBe('ember-dark');
    await page.getByRole('radio', { name: 'Tiếng Việt' }).click();
    await page.getByRole('button', { name: 'Tiếp', exact: true }).focus();
    await page.keyboard.press('Enter');

    await expect(intro(page, 'Bạn đang dùng gì?')).toBeVisible();
    await expect(page.getByRole('button', { name: /^Postman/ })).toBeFocused();
    await page.keyboard.press('Tab');
    await page.keyboard.press('Tab');
    await expect(page.getByRole('button', { name: /^Bắt đầu mới/ })).toBeFocused();
    await page.keyboard.press('Enter');

    const address = intro(page, 'Gửi request đầu tiên').getByRole('textbox');
    await expect(address).toHaveValue(/^http:\/\/127\.0\.0\.1:\d+\/xin-chao$/);
    await expect(address).toBeFocused();
    await page.keyboard.press('Enter');

    await expect(page.getByRole('button', { name: /^Đổi workspace, / })).toHaveAccessibleName(
      'Đổi workspace, đang mở Khu nháp',
    );
    await expect(page.getByText('200 OK').filter({ visible: true })).toBeVisible();
    await expect(page.getByText('Đây là response đầu tiên của bạn').first()).toBeVisible();
    await expect(opened(page)).toHaveCount(0);
    await page.reload();
    await expect(page.getByRole('contentinfo')).toBeVisible();
    await expect(opened(page)).toHaveCount(0);
  });

  test('tắt hẳn app rồi mở lại vẫn gửi lại được request đầu tiên', async ({ page }) => {
    const folder = await mkdtemp(join(tmpdir(), 's1post-e2e-'));
    const answered = page.getByText('200 OK').filter({ visible: true });
    let app = await startBridge(folder, { firstRun: true });
    try {
      await page.goto(app.url);
      await page.getByRole('button', { name: 'Next', exact: true }).click();
      await page.getByRole('button', { name: /^Start fresh/ }).click();
      await intro(page, 'Send your first request').getByRole('textbox').press('Enter');
      await expect(answered).toBeVisible();
      // Đợi bản nháp và cổng đã nhớ được ghi xuống rồi mới tắt.
      await expect
        .poll(async () => (await app.call('state.all')).app.introSample)
        .toBeGreaterThan(0);
      await page.waitForTimeout(800);
      await page.goto('about:blank');
      await app.stop();

      app = await startBridge(folder);
      await page.goto(app.url);
      await page.getByRole('button', { name: 'Send', exact: true }).click();
      await expect(answered).toBeVisible();
    } finally {
      await app.stop();
      await rm(folder, { recursive: true, force: true });
    }
  });

  test('tắt giữa chừng thì vào lại đúng bước, Esc là bỏ qua và không hỏi lại', async ({
    bridge,
    page,
  }) => {
    await page.goto(bridge.url);
    await page.getByRole('button', { name: 'Next', exact: true }).click();
    await expect(intro(page, 'What do you use today?')).toBeVisible();
    await expect.poll(async () => (await bridge.call('settings.get')).intro.step).toBe(2);
    await page.reload();
    await expect(intro(page, 'What do you use today?')).toBeVisible();
    await page.keyboard.press('Escape');
    await expect(opened(page)).toHaveCount(0);
    await expect(quick(page)).toBeFocused();
    await expect.poll(async () => (await bridge.call('settings.get')).intro.done).toBe(true);
    await page.reload();
    await expect(quick(page)).toBeVisible();
    await expect(opened(page)).toHaveCount(0);
  });

  test('chuyển từ Postman: đóng hộp thì quay lại đúng chỗ, tạo xong thì tới trang hướng dẫn', async ({
    bridge,
    page,
  }) => {
    await page.goto(bridge.url);
    await page.getByRole('button', { name: 'Next', exact: true }).click();
    await page.getByRole('button', { name: /^Postman/ }).click();
    const create = page.getByRole('dialog', { name: 'Create workspace' });
    await expect(create).toBeVisible();
    await page.keyboard.press('Escape');
    await expect(create).toHaveCount(0);
    await expect(intro(page, 'What do you use today?')).toBeVisible();

    await page.getByRole('button', { name: /^Another app/ }).click();
    await create.getByRole('textbox', { name: 'Name' }).fill('Old data 📦');
    await create.getByRole('textbox', { name: 'Folder' }).fill(join(bridge.folder, 'cu'));
    await create.getByRole('button', { name: 'Create', exact: true }).click();
    await expect(page.getByRole('dialog', { name: 'Import', exact: true })).toBeVisible();
    await expect(intro(page, 'What do you use today?')).toHaveCount(0);
    await expect.poll(async () => (await bridge.call('settings.get')).intro.done).toBe(true);
  });

  test('không mở được chỗ gửi ở bước cuối thì ở lại, chữ vừa gõ còn nguyên và gửi lại được', async ({
    bridge,
    page,
    server,
  }) => {
    await page.goto(bridge.url);
    await page.getByRole('button', { name: 'Next', exact: true }).click();
    await page.getByRole('button', { name: /^Start fresh/ }).click();
    const last = intro(page, 'Send your first request');
    await last.getByRole('textbox').fill(`${server.url}/books`);
    await page.route('**/rpc', (route) => route.abort());
    await page.keyboard.press('Enter');
    await expect(last.getByRole('alert')).toContainText("Can't reach the app's engine");
    await expect(last.getByRole('textbox')).toHaveValue(`${server.url}/books`);
    await page.unroute('**/rpc');
    await last.getByRole('textbox').press('Enter');
    await expect(page.getByText('200 OK').filter({ visible: true })).toBeVisible();
    await expect(opened(page)).toHaveCount(0);
  });

  test('địa chỉ không tới được ở bước cuối vẫn vào app, thấy lỗi và cách làm tiếp', async ({
    bridge,
    page,
  }) => {
    await page.goto(bridge.url);
    await page.getByRole('button', { name: 'Next', exact: true }).click();
    await page.getByRole('button', { name: /^Start fresh/ }).click();
    const address = intro(page, 'Send your first request').getByRole('textbox');
    await address.fill('http://127.0.0.1:1/khong-co-ai');
    await page.getByRole('button', { name: 'Send it' }).click();
    await expect(opened(page)).toHaveCount(0);
    await expect(page.getByRole('combobox', { name: 'URL' })).toHaveValue(/khong-co-ai$/);
    await expect(page.getByRole('button', { name: 'Send', exact: true })).toBeVisible();
    await expect(page.getByText(/refused|could not connect/i).first()).toBeVisible();
  });
});

test('người đã có workspace không thấy giới thiệu, mở lại được và gửi ngay trong đó', async ({
  bridge,
  openApp,
  page,
  workspace,
}) => {
  await bridge.call('settings.change', {
    change: { intro: { step: 0, done: false, tourDue: false } },
  });
  await openApp();
  await expect.poll(async () => (await bridge.call('settings.get')).intro.done).toBe(true);
  await expect(opened(page)).toHaveCount(0);

  await page.keyboard.press('Meta+k');
  await page.keyboard.type('Show the introduction');
  await page.keyboard.press('Enter');
  await expect(hello(page)).toBeVisible();
  await page.getByRole('button', { name: 'Next', exact: true }).click();
  await page.getByRole('button', { name: /^Start fresh/ }).click();
  await intro(page, 'Send your first request').getByRole('textbox').press('Enter');
  await expect(opened(page)).toHaveCount(0);
  await expect(page.getByText('200 OK').filter({ visible: true })).toBeVisible();
  await expect(switcher(page)).toHaveAccessibleName('Switch workspace, Cửa hàng sách is open');

  const second = await page.context().newPage();
  await second.goto(bridge.url.replace('#', `#workspace=${encodeURIComponent(workspace.path)}&`));
  await expect(second.getByRole('contentinfo')).toBeVisible();
  await expect(opened(second)).toHaveCount(0);
});

test('bỏ qua giới thiệu xong vẫn dùng màn chào như thường', async ({ bridge, page }) => {
  await bridge.call('settings.change', {
    change: { intro: { step: 0, done: false, tourDue: false } },
  });
  await page.goto(bridge.url);
  await skip(page).click();
  await expect(page.getByRole('button', { name: 'Create workspace' })).toBeVisible();
});
