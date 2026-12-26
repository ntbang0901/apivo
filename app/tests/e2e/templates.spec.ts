import { readdir, readFile } from 'node:fs/promises';
import { join } from 'node:path';
import { blankCollection, blankField, blankRequest } from '../../src/state/blank';
import { expect, test } from './app';

test('tạo collection từ mẫu, điền địa chỉ là gửi được ngay', async ({
  openApp,
  workspace: _,
  server,
}) => {
  const page = await openApp();
  await page.getByRole('button', { name: 'Tạo từ mẫu…' }).click();
  const dialog = page.getByRole('dialog', { name: 'Tạo collection từ mẫu' });
  await expect(dialog.getByRole('radio')).toHaveCount(8);
  await dialog.getByRole('radio', { name: /CRUD REST/ }).check();
  await dialog.getByRole('button', { name: 'Tạo mới' }).click();
  await expect(dialog.getByText('{{base}}/{{resource}}')).toBeVisible();
  await dialog.getByRole('textbox', { name: 'Tên collection' }).fill('API sách');
  await dialog.getByRole('textbox', { name: /Địa chỉ API/ }).fill(server.url);
  await dialog.getByRole('textbox', { name: /Tên loại dữ liệu/ }).fill('books');
  await dialog.getByRole('button', { name: 'Tạo collection' }).click();

  await expect(page.getByRole('textbox', { name: 'Tên request' })).toHaveValue('Danh sách');
  await expect(page.getByRole('treeitem', { name: 'API sách' })).toBeVisible();
  await page.keyboard.press('Meta+Enter');
  await expect(page.getByText('200 OK')).toBeVisible();
  expect(server.received.at(-1)).toMatchObject({ method: 'GET', path: '/books' });
});

test('lưu collection làm mẫu thì bỏ lại giá trị bí mật, rồi xóa mẫu đó', async ({
  openApp,
  workspace,
  bridge,
}) => {
  const hidden = 'mot-hai-ba-bon-nam';
  const collection = await workspace.add({
    kind: 'collection',
    ...blankCollection('API kho'),
    headers: [blankField({ name: 'X-Api-Key', value: hidden })],
  });
  const place = { parent: collection };
  const url = 'http://localhost/kho';
  await workspace.add({ kind: 'request', ...blankRequest({ name: 'Tồn kho', url }) }, place);
  const page = await openApp();
  await page.getByRole('treeitem', { name: /API kho/ }).click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Lưu collection này làm mẫu…' }).click();
  await page.getByRole('textbox', { name: 'Tên mẫu' }).fill('Kho của tôi');
  await page.keyboard.press('Enter');
  await expect(page.getByText(/Đã bỏ trống .*X-Api-Key/)).toBeVisible();
  const folder = join(bridge.folder, 'data', 'templates');
  const [saved = ''] = await readdir(folder);
  const content = await readFile(join(folder, saved), 'utf8');
  expect(content).toContain('Tồn kho');
  expect(content).not.toContain(hidden);

  await page.getByRole('button', { name: 'Xem mẫu' }).click();
  const dialog = page.getByRole('dialog', { name: 'Tạo collection từ mẫu' });
  await expect(dialog.getByRole('radio', { name: /Kho của tôi/ })).toBeChecked();
  await dialog.getByRole('button', { name: 'Xóa mẫu “Kho của tôi”' }).click();
  await page.getByRole('button', { name: 'Xóa mẫu', exact: true }).click();
  await expect(dialog.getByRole('radio')).toHaveCount(8);
  expect(await readdir(folder)).toEqual([]);
});
