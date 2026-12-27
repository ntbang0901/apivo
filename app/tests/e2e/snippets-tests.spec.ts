import { blankCollection, blankEnvironment, blankRequest } from '../../src/state/blank';
import { expect, test } from './app';

const RECIPES = [
  'Mã trạng thái là 200',
  'Mã trạng thái là một trong các mã',
  'Trả lời trong 500 ms',
  'JSON có giá trị đúng',
  'Body có chứa chữ',
  'Server có đặt cookie',
  'Đang chạy đúng môi trường',
  'Có header Content-Type',
  'JSON đúng với schema',
];

test('mọi mẫu kiểm tra chèn từ danh sách đều chạy được và đạt', async ({
  openApp,
  server,
  workspace,
}) => {
  await workspace.add({ kind: 'environment', ...blankEnvironment('Staging') });
  const request = blankRequest({ name: 'Đúng mẫu', url: `${server.url}/dung-mau` });
  const shop = await workspace.add({ kind: 'collection', ...blankCollection('Kho') });
  await workspace.add({ kind: 'request', ...request }, { parent: shop });
  const page = await openApp();
  await page.keyboard.press('Meta+e');
  const picker = page.getByRole('dialog', { name: 'Chọn môi trường' });
  await picker.getByRole('button', { name: 'Staging', exact: true }).click();
  await expect(picker).toBeHidden();
  await page.getByRole('treeitem', { name: /Kho/ }).click();
  await page.getByRole('treeitem', { name: /Đúng mẫu/ }).dblclick();
  await page.getByRole('tab', { name: 'Scripts' }).click();
  await page.getByRole('tab', { name: 'Sau khi nhận' }).click();
  const code = page.getByRole('textbox', { name: 'Sau khi nhận' });
  for (const title of RECIPES) {
    await code.click();
    await page.keyboard.press('Meta+ArrowDown');
    await page.getByRole('combobox', { name: 'Chèn mẫu' }).click();
    await page.getByRole('option', { name: title, exact: true }).click();
  }
  await page.keyboard.press('Meta+Enter');
  const all = `${RECIPES.length}/${RECIPES.length}`;
  await expect(page.getByRole('tab', { name: `Kết quả test ${all}` })).toBeVisible();
});
