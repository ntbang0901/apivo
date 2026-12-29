import { expect, test } from './app';
import { fillSample } from './sample';

test('two requests side by side, edit and send each', async ({ openApp, workspace, server }) => {
  await fillSample(workspace, server.url);
  const page = await openApp();
  await page.getByRole('treeitem', { name: /API cửa hàng/ }).click();
  await page.getByRole('treeitem', { name: 'Sách' }).click();
  await page.getByRole('treeitem', { name: /Danh sách sách/ }).dblclick();
  await page.getByRole('treeitem', { name: /Đăng nhập/ }).dblclick();
  await page.getByRole('tab', { name: /Đăng nhập/ }).click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Split right' }).click();

  const pane = (index: number) => page.locator('[data-tabset]').nth(index);
  const address = (index: number) => pane(index).getByRole('combobox', { name: 'URL' });
  await expect(address(0)).toHaveText(/books/);
  await expect(address(1)).toHaveText('{{host}}/login');
  await expect(page.getByRole('tablist', { name: 'Tabs, pane 2' })).toBeVisible();

  // The send key must follow the pane just clicked, even without changing tabs.
  await address(1).click();
  await page.keyboard.press('Meta+ArrowRight');
  await page.keyboard.type('?ben=phai');
  await page.keyboard.press('Meta+Enter');
  // The pane is narrow so sections collapse, while the status code still shows.
  await expect(pane(1).getByRole('button', { name: /^200/ })).toBeVisible();
  await expect(pane(0).getByRole('button', { name: 'Send + Save as example' })).toBeVisible();

  await address(0).click();
  await page.keyboard.press('Meta+Enter');
  await expect(pane(0).getByRole('button', { name: /^200/ })).toBeVisible();
  await expect(address(1)).toHaveText('{{host}}/login?ben=phai');
});
