import { readdir, readFile } from 'node:fs/promises';
import { join } from 'node:path';
import { expect, test } from './app';
import { fillSample } from './sample';

test('biến bí mật dùng được khi gửi nhưng không nằm trong file nào của workspace', async ({
  openApp,
  workspace,
  server,
}) => {
  await fillSample(workspace, server.url);
  const page = await openApp();
  await page.getByRole('navigation').getByRole('button', { name: 'Môi trường' }).click();
  await page.getByRole('button', { name: 'Dùng Máy tôi' }).click();
  await page.getByRole('button', { name: 'Máy tôi', exact: true }).first().dblclick();

  const table = page.getByRole('table', { name: 'Biến' });
  await table.getByRole('combobox', { name: 'Tên, dòng 3' }).click();
  await page.keyboard.type('khoa');
  await table.getByRole('button', { name: 'Giữ bí mật, không ghi vào file' }).nth(1).click();
  await table.getByRole('textbox', { name: 'Giá trị bí mật, dòng 3' }).click();
  await page.keyboard.type('gia-tri-rieng');
  await page.keyboard.press('Meta+s');
  await expect(page.getByRole('button', { name: 'Lưu', exact: true })).toBeDisabled();

  await page.getByRole('navigation').getByRole('button', { name: 'Collections' }).click();
  await page.getByRole('treeitem', { name: /API cửa hàng/ }).click();
  await page.getByRole('treeitem', { name: /Đăng nhập/ }).dblclick();
  await page
    .getByRole('tab', { name: /^Headers/ })
    .first()
    .click();
  await page.getByRole('combobox', { name: 'Tên, dòng 1' }).filter({ visible: true }).click();
  await page.keyboard.type('X-Khoa');
  await page.getByRole('combobox', { name: 'Giá trị, dòng 1' }).filter({ visible: true }).click();
  await page.keyboard.type('{{khoa}}');
  await page.getByRole('button', { name: 'Gửi', exact: true }).click();
  await expect(page.getByText('200 OK')).toBeVisible();
  expect(server.received.at(-1)?.headers['x-khoa']).toBe('gia-tri-rieng');

  const files = (await readdir(workspace.path, { recursive: true })).filter((name) =>
    name.endsWith('.yaml'),
  );
  const texts = await Promise.all(
    files.map((name) => readFile(join(workspace.path, name), 'utf8')),
  );
  expect(texts.join('\n')).toContain('khoa');
  expect(texts.join('\n')).not.toContain('gia-tri-rieng');
});
