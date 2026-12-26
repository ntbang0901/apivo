import { expect, test } from './app';
import { fillSample } from './sample';

test('hai request đặt cạnh nhau, sửa và gửi từng bên', async ({ openApp, workspace, server }) => {
  await fillSample(workspace, server.url);
  const page = await openApp();
  await page.getByRole('treeitem', { name: /API cửa hàng/ }).click();
  await page.getByRole('treeitem', { name: 'Sách' }).click();
  await page.getByRole('treeitem', { name: /Danh sách sách/ }).dblclick();
  await page.getByRole('treeitem', { name: /Đăng nhập/ }).dblclick();
  await page.getByRole('tab', { name: /Đăng nhập/ }).click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Tách sang phải' }).click();

  const pane = (index: number) => page.locator('[data-tabset]').nth(index);
  const address = (index: number) => pane(index).getByRole('combobox', { name: 'Địa chỉ' });
  await expect(address(0)).toHaveText(/books/);
  await expect(address(1)).toHaveText('{{host}}/login');
  await expect(page.getByRole('tablist', { name: 'Các tab, khung 2' })).toBeVisible();

  // Phím gửi phải theo đúng khung vừa bấm vào, dù không đổi tab nào.
  await address(1).click();
  await page.keyboard.press('Meta+ArrowRight');
  await page.keyboard.type('?ben=phai');
  await page.keyboard.press('Meta+Enter');
  await expect(pane(1).getByRole('tablist', { name: 'Các mục của response' })).toBeVisible();
  await expect(pane(0).getByText('Response sẽ hiện ở đây')).toBeVisible();

  await address(0).click();
  await page.keyboard.press('Meta+Enter');
  await expect(pane(0).getByRole('tablist', { name: 'Các mục của response' })).toBeVisible();
  await expect(address(1)).toHaveText('{{host}}/login?ben=phai');
});
