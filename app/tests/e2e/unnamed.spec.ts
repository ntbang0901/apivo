import { blankCollection, blankEnvironment, blankRequest } from '../../src/state/blank';
import { expect, test } from './app';

test('câu hỏi về thứ tên rỗng vẫn nói rõ đó là thứ chưa đặt tên', async ({
  openApp,
  workspace,
  server,
}) => {
  const shop = await workspace.add({ kind: 'collection', ...blankCollection('Kho') });
  await workspace.add(
    { kind: 'request', ...blankRequest({ name: '', method: 'DELETE', url: `${server.url}/echo` }) },
    { parent: shop },
  );
  const real = { careful: true, confirmChanges: true };
  await workspace.add({ kind: 'environment', ...blankEnvironment(''), ...real });
  const page = await openApp();
  await page.getByRole('treeitem', { name: /Kho/ }).click();
  await page.getByRole('treeitem', { name: /Chưa đặt tên/ }).dblclick();
  await page.getByRole('button', { name: /^Môi trường:/ }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Chưa đặt tên', exact: true }).click();
  await page.keyboard.press('Meta+Enter');
  await expect(page.getByRole('dialog', { name: 'Gửi DELETE trong Chưa đặt tên?' })).toBeVisible();
  await page.keyboard.press('Escape');

  const address = page.getByRole('combobox', { name: 'Địa chỉ' }).filter({ visible: true });
  await address.press('Meta+ArrowRight');
  await page.keyboard.type('?a=1');
  await page.keyboard.press('Meta+w');
  const leaving = page.getByRole('dialog', { name: 'Lưu “Chưa đặt tên” trước khi đóng?' });
  await expect(leaving).toBeVisible();
});

test('biến toàn cục mang đúng tên của nó ở trang chủ', async ({ openApp }) => {
  const page = await openApp();
  await page.getByRole('contentinfo').getByRole('button', { name: 'Biến toàn cục' }).click();
  await expect(page.getByRole('tab', { name: 'Biến toàn cục' })).toBeVisible();
  await page.getByRole('button', { name: 'Trang chủ' }).click();
  const recent = page.getByRole('list', { name: 'Làm tiếp' }).getByRole('listitem');
  await expect(recent).toHaveText([/^Biến toàn cục/]);
});
