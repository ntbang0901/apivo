import { expect, test } from './app';
import { fillSample } from './sample';

test('bấm một lần mở tab tạm, sửa rồi thì tab được giữ, đóng thì hỏi lưu', async ({
  openApp,
  workspace,
  server,
}) => {
  await fillSample(workspace, server.url);
  const page = await openApp();
  const tabs = page.getByRole('tablist').first();
  await page.getByRole('treeitem', { name: /API cửa hàng/ }).click();
  await page.getByRole('treeitem', { name: 'Sách' }).click();
  await page.getByRole('treeitem', { name: /Thêm sách/ }).click();
  await page.getByRole('treeitem', { name: /Danh sách sách/ }).click();
  await expect(tabs.getByRole('tab')).toHaveText([/Danh sách sách/]);

  await page.getByRole('combobox', { name: 'Địa chỉ' }).click();
  await page.keyboard.press('Meta+ArrowRight');
  await page.keyboard.type('&sort=price');
  await page.getByRole('treeitem', { name: /Thêm sách/ }).click();
  await expect(tabs.getByRole('tab')).toHaveText([/Danh sách sách/, /Thêm sách/]);

  await tabs.getByRole('tab', { name: /Danh sách sách/ }).click();
  await page.keyboard.press('Meta+w');
  const dialog = page.getByRole('dialog');
  await expect(dialog).toContainText('Danh sách sách');
  await dialog.getByRole('button', { name: 'Lưu', exact: true }).click();
  await expect(tabs.getByRole('tab')).toHaveText([/Thêm sách/]);

  await page.keyboard.press('Meta+Shift+t');
  await expect(tabs.getByRole('tab')).toHaveText([/Thêm sách/, /Danh sách sách/]);
  await expect(
    page.getByRole('combobox', { name: 'Địa chỉ' }).filter({ visible: true }),
  ).toHaveText('{{host}}/books?page={{page}}&size=20&sort=price');
});
