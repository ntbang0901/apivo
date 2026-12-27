import type { Page } from '@playwright/test';
import { expect, test } from './app';
import { fillSample } from './sample';

/** Mở nhãn, đọc nhãn nằm cạnh phần tử cần tới rồi gõ nó, như mắt người dùng làm. */
async function jumpTo(
  page: Page,
  role: 'button' | 'combobox' | 'textbox' | 'treeitem' | 'tab',
  name: string | RegExp,
) {
  const box = await page.getByRole(role, { name }).first().boundingBox();
  await page.keyboard.press('Meta+Semicolon');
  await expect(page.locator('[data-jump]')).toBeVisible();
  const label = await page.locator('[data-jump] [aria-hidden]').evaluateAll(
    (badges, { x, y }) => {
      const away = (badge: Element) => {
        const at = badge.getBoundingClientRect();
        return Math.hypot(at.left - x, at.top - y);
      };
      return badges.toSorted((a, b) => away(a) - away(b))[0]?.textContent ?? '';
    },
    { x: (box?.x ?? 0) - 2, y: (box?.y ?? 0) - 4 },
  );
  for (const letter of label) await page.keyboard.press(`Key${letter}`);
  await expect(page.locator('[data-jump]')).toHaveCount(0);
}

test('từ lúc mở app tới lúc gửi xong chỉ dùng bàn phím và nhãn', async ({ openApp, server }) => {
  const page = await openApp();
  await jumpTo(page, 'button', /^Gửi một request/);
  const address = page.getByRole('combobox', { name: 'Địa chỉ' });
  await expect(address).toBeVisible();
  await jumpTo(page, 'tab', 'Headers');
  await expect(page.getByRole('tab', { name: 'Headers' }).first()).toHaveAttribute(
    'aria-selected',
    'true',
  );
  await jumpTo(page, 'combobox', 'Địa chỉ');
  await expect(address).toBeFocused();
  await page.keyboard.type(`${server.url}/books`);
  await jumpTo(page, 'button', /^Gửi$/);
  await expect(page.getByText('200 OK')).toBeVisible();
});

test('nhãn theo đúng chỗ khi chữ to, phím khác thì thôi và trả con trỏ về', async ({
  openApp,
  server,
  workspace,
}) => {
  await fillSample(workspace, server.url);
  const page = await openApp();
  for (let i = 0; i < 5; i++) await page.keyboard.press('Meta+Equal');
  await jumpTo(page, 'treeitem', /API cửa hàng/);
  await jumpTo(page, 'treeitem', /Đăng nhập/);
  const address = page.getByRole('combobox', { name: 'Địa chỉ' });
  await jumpTo(page, 'combobox', 'Địa chỉ');
  await expect(address).toBeFocused();
  await page.keyboard.press('Meta+Semicolon');
  await page.keyboard.press('Escape');
  await expect(page.locator('[data-jump]')).toHaveCount(0);
  await expect(address).toBeFocused();
  await page.keyboard.press('Meta+Semicolon');
  await page.keyboard.press('KeyZ');
  await expect(page.locator('[data-jump]')).toHaveCount(0);
  await expect(address).toHaveText('{{host}}/login');
});

test('hộp thoại đang mở thì nhãn chỉ nằm trong hộp đó', async ({ openApp }) => {
  const page = await openApp();
  await page.keyboard.press('Meta+t');
  await expect(page.getByRole('combobox', { name: 'Địa chỉ' })).toBeFocused();
  await page.keyboard.type('https://a.test/x');
  await page.keyboard.press('Meta+s');
  const dialog = page.getByRole('dialog');
  await expect(dialog).toBeVisible();
  const inside = await dialog.boundingBox();
  await page.keyboard.press('Meta+Semicolon');
  const badges = page.locator('[data-jump] [aria-hidden]');
  await expect(badges.first()).toBeVisible();
  for (const badge of await badges.all()) {
    const box = await badge.boundingBox();
    expect(box?.x).toBeGreaterThan((inside?.x ?? 0) - 4);
    expect(box?.y).toBeGreaterThan((inside?.y ?? 0) - 6);
  }
  await page.keyboard.press('Escape');
  await expect(dialog).toBeVisible();
  await jumpTo(page, 'button', 'Hủy');
  await expect(dialog).toHaveCount(0);
});

test('mở thêm một tab thì chỉ thêm một nhãn, nút đóng đang ẩn không chiếm nhãn nào', async ({
  openApp,
}) => {
  const page = await openApp();
  const count = async () => {
    await page.keyboard.press('Meta+;');
    const labels = page.locator('[data-jump] [aria-hidden="true"]');
    await expect(labels.first()).toBeVisible();
    const found = await labels.count();
    await page.keyboard.press('Escape');
    return found;
  };
  const tabs = page.getByRole('tablist').first().getByRole('tab');
  await page.keyboard.press('Meta+t');
  await expect(tabs).toHaveCount(1);
  await page.keyboard.press('Meta+t');
  await expect(tabs).toHaveCount(2);
  const before = await count();
  await page.keyboard.press('Meta+t');
  await expect(tabs).toHaveCount(3);
  expect(await count()).toBe(before + 1);
});
