import { readdir, readFile } from 'node:fs/promises';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import { blankCollection, blankField, blankRequest } from '../../src/state/blank';
import { expect, type TestWorkspace, test } from './app';

const shown = { visible: true } as const;
const tree = (page: Page, name: string | RegExp) => page.getByRole('treeitem', { name });
const tab = (page: Page, name: string | RegExp) =>
  page.getByRole('tablist', { name: 'Các tab' }).getByRole('tab', { name });
const body = (page: Page) =>
  page.getByRole('textbox', { name: 'Body của response trong ví dụ' }).filter(shown);
const button = (page: Page, name: string) =>
  page.getByRole('button', { name, exact: true }).filter(shown);

async function shop({ add }: TestWorkspace, url: string, name: string, path: string) {
  const collection = await add({
    kind: 'collection',
    ...blankCollection('Kho'),
    variables: [{ name: 'host', value: url, description: '', secret: false, enabled: true }],
  });
  const request = blankRequest({
    name,
    url: `{{host}}/${path}`,
    headers: [blankField({ name: 'X-Kho', value: 'Ha Noi' })],
  });
  return add({ kind: 'request', ...request }, { parent: collection });
}

async function send(page: Page, name: string) {
  await tree(page, 'Kho').click();
  await tree(page, new RegExp(name)).click();
  await expect(page.getByRole('textbox', { name: 'Tên request' })).toHaveValue(name);
  await page.keyboard.press('Meta+Enter');
  await expect(page.getByText('200 OK', { exact: true }).filter(shown)).toBeVisible();
}

/** Mọi chữ trong các file của workspace. */
async function filesOf(folder: string): Promise<string> {
  const entries = await readdir(folder, { recursive: true, withFileTypes: true });
  const files = entries.filter((entry) => entry.isFile());
  const texts = files.map((entry) => readFile(join(entry.parentPath, entry.name), 'utf8'));
  return (await Promise.all(texts)).join('\n');
}

test('lưu response làm ví dụ, sửa rồi lưu, tải lại vẫn còn, dùng thử thì gửi được', async ({
  openApp,
  workspace,
  server,
}) => {
  await shop(workspace, server.url, 'Tồn kho', 'stock');
  let page = await openApp();
  await send(page, 'Tồn kho');
  await page.keyboard.press('Meta+Shift+e');
  await expect(page.getByText('Đã lưu ví dụ')).toBeVisible();
  await expect(tree(page, /200 OK/)).toBeVisible();

  const name = page.getByRole('textbox', { name: 'Tên ví dụ' }).filter(shown);
  await expect(name).toHaveValue('200 OK');
  await name.fill('Còn hàng');
  await name.press('Enter');
  await tree(page, /Còn hàng/).click();
  await expect(tab(page, /Còn hàng/)).toHaveAttribute('aria-selected', 'true');
  await expect(
    page.getByRole('combobox', { name: 'Địa chỉ trong ví dụ' }).filter(shown),
  ).toHaveText('{{host}}/stock');
  await expect(body(page)).toContainText('Vừa kiểm kho');

  await body(page).click();
  await page.keyboard.press('Meta+a');
  await page.keyboard.type('{ "trống": true }');
  const saveButton = button(page, 'Lưu');
  await expect(saveButton).toBeEnabled();
  await page.keyboard.press('Meta+s');
  await expect(saveButton).toBeDisabled();

  page = await openApp();
  await expect(tab(page, /Còn hàng/)).toHaveAttribute('aria-selected', 'true');
  await expect(body(page)).toContainText('"trống": true');
  await expect(tree(page, /Còn hàng/)).toBeVisible();

  const before = server.received.length;
  await button(page, 'Dùng thử').click();
  await expect(page.getByRole('textbox', { name: 'Tên request' }).filter(shown)).toHaveValue(
    'Tồn kho – Còn hàng',
  );
  await page.keyboard.press('Meta+Enter');
  await expect(page.getByText('200 OK', { exact: true }).filter(shown)).toBeVisible();
  expect(server.received).toHaveLength(before + 1);
  expect(server.received.at(-1)).toMatchObject({
    path: '/stock',
    headers: { 'x-kho': 'Ha Noi' },
  });
});

test('token và cookie trong response không vào file của workspace', async ({
  openApp,
  workspace,
  server,
}) => {
  const request = await shop(workspace, server.url, 'Đăng nhập', 'login');
  await workspace.call('variables.set', {
    scope: 'globals',
    name: 'token',
    value: 'abc123',
    secret: true,
  });
  const page = await openApp();
  await send(page, 'Đăng nhập');
  await button(page, 'Lưu làm ví dụ').click();
  await expect(page.getByText(/Đã che \d+ chỗ có giá trị bí mật/)).toBeVisible();
  const { doc } = await workspace.call('item.read', { id: request });
  expect(doc.kind === 'request' && doc.examples).toHaveLength(1);
  const files = await filesOf(workspace.path);
  expect(files).toContain('200 OK');
  expect(files).not.toContain('abc123');
  expect(files).not.toContain('s-1');
});

test('viết ví dụ bằng tay, xem nó ở khung response mà không gửi gì', async ({
  openApp,
  workspace,
  server,
}) => {
  await shop(workspace, server.url, 'Sách mới', 'books');
  const page = await openApp();
  await tree(page, 'Kho').click();
  await tree(page, /Sách mới/).click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Thêm ví dụ trống' }).click();
  await expect(tab(page, /Ví dụ mới/)).toHaveAttribute('aria-selected', 'true');
  const status = page.getByRole('combobox', { name: 'Mã trạng thái của ví dụ' });
  await status.fill('404');
  await status.press('Enter');
  await expect(status).toHaveValue('404 Not Found');
  await body(page).click();
  await page.keyboard.type('{"lỗi":"Hết sách"}');
  await button(page, 'Làm đẹp').click();
  await expect(body(page).locator('.cm-line')).toHaveCount(3);
  await page.keyboard.press('Meta+s');
  await expect(button(page, 'Lưu')).toBeDisabled();

  await tree(page, /Sách mới/).click();
  await button(page, 'Xem ví dụ “Ví dụ mới”').click();
  await expect(page.getByText('Đây là ví dụ “Ví dụ mới”, request chưa được gửi')).toBeVisible();
  await expect(page.getByText('404 Not Found', { exact: true }).filter(shown)).toBeVisible();
  await expect(page.getByText('Hết sách').filter(shown)).toBeVisible();
  expect(server.received).toHaveLength(0);
});

test('kết quả tìm trong ví dụ mở đúng ô của ví dụ', async ({ openApp, workspace, server }) => {
  await shop(workspace, server.url, 'Tồn kho', 'stock');
  const page = await openApp();
  await send(page, 'Tồn kho');
  await button(page, 'Lưu làm ví dụ').click();
  await expect(tree(page, /200 OK/)).toBeVisible();
  await page.keyboard.press('Meta+Shift+f');
  await page.keyboard.type('Vừa kiểm kho');
  await page.getByRole('treeitem', { name: /Ví dụ · 200 OK · Body/ }).click();
  await expect(tab(page, /200 OK/)).toHaveAttribute('aria-selected', 'true');
  await expect
    .poll(() => page.evaluate(() => String(document.getSelection())))
    .toBe('Vừa kiểm kho');
});
