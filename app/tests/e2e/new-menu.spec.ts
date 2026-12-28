import { expect, test } from './app';

test('⌘N mở menu tạo mới, gõ là tìm, Enter là tạo', async ({ openApp }) => {
  const page = await openApp();
  const menu = page.getByRole('menu').first();
  await page.keyboard.press('Meta+n');
  const box = menu.getByRole('textbox');
  await expect(box).toBeFocused();
  await expect(menu.getByRole('menuitem').first()).toHaveText(/Request/);
  await expect(menu.getByRole('menuitem', { name: 'gRPC' })).toHaveCount(0);

  await page.keyboard.type('gr');
  await expect(menu.getByRole('menuitem', { name: /gRPC/ })).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(page.getByRole('menu')).toHaveCount(0);

  await page.keyboard.press('Meta+n');
  await expect(box).toHaveValue('');
  await page.keyboard.type('websocket');
  await page.keyboard.press('Enter');
  await expect(page.getByRole('menu')).toHaveCount(0);
  await expect(page.locator('[data-tab]')).toHaveCount(1);
  await expect(page.locator('[data-tab]')).toHaveText(/WS|WebSocket/i);

  await page.keyboard.press('Meta+n');
  await page.keyboard.type('zzzz');
  await expect(menu.getByText('Không có thứ nào khớp')).toBeVisible();
  await page.keyboard.press('Enter');
  await expect(box).toBeFocused();
});

test('đi trong menu tạo mới bằng mũi tên, gõ tiếp thì quay lại ô tìm', async ({ openApp }) => {
  const page = await openApp();
  await page.keyboard.press('Meta+n');
  const menu = page.getByRole('menu').first();
  const box = menu.getByRole('textbox');
  await expect(box).toBeFocused();
  await page.keyboard.press('ArrowDown');
  await expect(menu.getByRole('menuitem').nth(1)).toBeFocused();
  await page.keyboard.press('ArrowDown');
  await expect(menu.getByRole('menuitem').nth(2)).toBeFocused();
  await page.keyboard.type('mock');
  await expect(box).toHaveValue('mock');
  await expect(menu.getByRole('menuitem')).toHaveCount(1);
  await box.fill('');

  // Enter ngay khi vừa mở: vào menu con của Request, Enter nữa là có request HTTP.
  await page.keyboard.press('Enter');
  const http = page.getByRole('menuitem', { name: /HTTP/ });
  await expect(http).toBeFocused();
  await page.keyboard.press('Enter');
  await expect(page.getByRole('menu')).toHaveCount(0);
  await expect(
    page.getByRole('combobox', { name: 'Địa chỉ' }).filter({ visible: true }),
  ).toBeFocused();
});

test('rê chuột qua mục rồi gõ vẫn là tìm, thanh bên đang cất vẫn mở được', async ({ openApp }) => {
  const page = await openApp();
  await page.getByRole('button', { name: 'Tạo mới' }).click();
  const menu = page.getByRole('menu').first();
  const box = menu.getByRole('textbox');
  await expect(box).toBeFocused();
  await menu.getByRole('menuitem', { name: /Mock/ }).hover();
  await page.keyboard.type('coll');
  await expect(box).toHaveValue('coll');
  await page.keyboard.press('Escape');
  await expect(page.getByRole('menu')).toHaveCount(0);

  await page.keyboard.press('Meta+\\');
  await expect(page.getByRole('button', { name: 'Tạo mới' })).toBeHidden();
  await page.keyboard.press('Meta+n');
  await expect(box).toBeFocused();
  await page.mouse.click(700, 600);
  await expect(page.getByRole('menu')).toHaveCount(0);
});
