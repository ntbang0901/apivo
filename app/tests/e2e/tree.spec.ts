import { expect, test } from './app';
import { fillSample } from './sample';

test('đổi tên, nhân đôi, xóa rồi lấy lại, chỉ bằng bàn phím', async ({
  openApp,
  workspace,
  server,
}) => {
  await fillSample(workspace, server.url);
  const page = await openApp();
  const row = (name: string) => page.getByRole('treeitem', { name: new RegExp(name) });
  await row('API cửa hàng').click();
  await row('Đăng nhập').click();
  await page.keyboard.press('F2');
  await page.keyboard.press('Meta+a');
  await page.keyboard.type('Vào cửa');
  await page.keyboard.press('Enter');
  await expect(row('Vào cửa')).toBeVisible();
  await expect(row('Đăng nhập')).toHaveCount(0);

  await page.keyboard.press('Meta+d');
  await expect(row('Vào cửa')).toHaveCount(2);

  await page.keyboard.press('Meta+Backspace');
  await expect(row('Vào cửa')).toHaveCount(1);
  await page.getByRole('button', { name: 'Hoàn tác' }).click();
  await expect(row('Vào cửa')).toHaveCount(2);
});

test('kéo một request sang folder khác', async ({ openApp, workspace, server }) => {
  const { books, login } = await fillSample(workspace, server.url);
  const page = await openApp();
  await page.getByRole('treeitem', { name: /API cửa hàng/ }).click();
  await page
    .getByRole('treeitem', { name: /Đăng nhập/ })
    .dragTo(page.getByRole('treeitem', { name: 'Sách' }));
  await expect
    .poll(async () => (await workspace.call('workspace.tree', {})).nodes[login]?.parent)
    .toBe(books);
});
