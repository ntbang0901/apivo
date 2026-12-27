import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { expect, test } from './app';

/** Toàn bộ chữ trong các file của workspace. */
const filesOf = (folder: string) =>
  readdirSync(folder, { recursive: true, withFileTypes: true })
    .filter((entry) => entry.isFile())
    .map((entry) => readFileSync(join(entry.parentPath, entry.name), 'utf8'))
    .join('\n');

test('giá trị Current được gửi đi, file giữ Initial cho tới khi Persist all', async ({
  openApp,
  workspace,
  server,
}) => {
  const collection = await workspace.add({
    kind: 'collection',
    name: 'Cửa hàng',
    variables: [
      { name: 'goc', value: 'chung' },
      { name: 'cong', value: '80' },
      { name: 'khoa', secret: true },
    ],
  } as never);
  await workspace.add(
    {
      kind: 'request',
      name: 'Xem sách',
      method: 'GET',
      url: `${server.url}/books?g={{goc}}&c={{cong}}`,
    } as never,
    { parent: collection } as never,
  );
  const page = await openApp();
  const tree = page.getByRole('tree', { name: 'Collections' });
  const variables = async () => {
    await tree.getByRole('treeitem', { name: 'Cửa hàng', exact: true }).dblclick();
    await page.getByRole('tab', { name: /^Biến/ }).click();
  };
  const current = (row: number) => page.getByRole('combobox', { name: `Current, dòng ${row}` });

  await variables();
  await page.getByRole('button', { name: 'Hai cột Initial và Current' }).click();
  await current(1).fill('rieng');
  await current(2).fill('81');
  await page.getByLabel('Giá trị bí mật, dòng 3').fill('rat-kin');
  await current(1).click();

  // Bấm đúp mở tab thì cây gập lại, bấm thêm một lần để mở ra.
  await tree.getByRole('treeitem', { name: 'Cửa hàng', exact: true }).click();
  await tree.getByRole('treeitem', { name: /Xem sách/ }).click();
  await page.getByRole('button', { name: 'Gửi', exact: true }).click();
  await expect.poll(() => server.received.at(-1)?.path).toBe('/books?g=rieng&c=81');
  expect(filesOf(workspace.path)).toContain('chung');
  expect(filesOf(workspace.path)).not.toContain('rieng');

  await variables();
  await page.getByRole('button', { name: 'Persist all' }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Ghi vào file' }).click();
  await expect(page.getByText('Đã ghi 2 giá trị vào Initial')).toBeVisible();
  expect(filesOf(workspace.path)).toContain('rieng');
  expect(filesOf(workspace.path)).not.toContain('rat-kin');

  await page.getByRole('button', { name: 'Hoàn tác' }).click();
  await expect.poll(() => filesOf(workspace.path)).not.toContain('rieng');
  await expect(current(1)).toHaveValue('rieng');

  await page.getByRole('button', { name: 'Reset all' }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Bỏ', exact: true }).click();
  await expect(current(1)).toHaveValue('');
  await expect(current(1)).toHaveAttribute('placeholder', 'chung');
  await page.getByRole('button', { name: 'Hoàn tác' }).click();
  await expect(current(2)).toHaveValue('81');
});
