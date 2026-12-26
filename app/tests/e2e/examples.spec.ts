import { copyFile, readdir, readFile } from 'node:fs/promises';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import { blankCollection, blankField, blankRequest } from '../../src/state/blank';
import { exampleOf } from '../examples';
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

test('đặt mốc, server đổi dữ liệu thì báo khác mấy chỗ, bỏ qua một chỗ thì đếm lại', async ({
  openApp,
  workspace,
  server,
}) => {
  const request = await shop(workspace, server.url, 'Tồn kho', 'stock');
  const page = await openApp();
  await send(page, 'Tồn kho');
  await button(page, 'Lưu làm ví dụ').click();
  await button(page, 'Đặt làm mốc').click();
  await expect(button(page, 'Giống mốc')).toBeVisible();

  await page.keyboard.press('Meta+Enter');
  await button(page, 'Khác mốc 3 chỗ').click();
  await expect(tab(page, /So: Tồn kho/)).toHaveAttribute('aria-selected', 'true');
  const list = page.getByRole('list', { name: 'Những chỗ khác nhau' });
  await expect(list.getByRole('listitem')).toHaveCount(3);
  await expect(page.getByRole('heading', { name: 'Khác nhau 3 chỗ' })).toBeVisible();
  const left = list.getByRole('listitem').filter({ hasText: '$.items[0].left' });
  await expect(left).toContainText('5 thành 4');
  await left.getByRole('button', { name: /items/ }).click();
  await expect(page.getByRole('region', { name: 'So hai bản' })).toContainText('Vừa kiểm kho');

  await left.getByRole('button', { name: 'Bỏ qua chỗ này' }).click();
  await page.getByRole('menuitem', { name: 'Bỏ qua $.items[*].left' }).click();
  await expect(page.getByRole('heading', { name: 'Khác nhau 2 chỗ' })).toBeVisible();
  const { doc } = await workspace.call('item.read', { id: request });
  expect(doc.kind === 'request' && doc.examples[0]?.rules.ignored).toEqual(['$.items[*].left']);

  await tab(page, /GET/).click();
  await page.keyboard.press('Meta+Enter');
  await expect.poll(() => server.received.length).toBe(3);
  await expect(button(page, 'Khác mốc 2 chỗ')).toBeVisible();
});

test('chọn hai lần gửi trong lịch sử rồi so hai response', async ({
  openApp,
  workspace,
  server,
}) => {
  await shop(workspace, server.url, 'Tồn kho', 'stock');
  const page = await openApp();
  await send(page, 'Tồn kho');
  await page.keyboard.press('Meta+Enter');
  await expect.poll(() => server.received.length).toBe(2);
  await page.keyboard.press('Meta+Shift+y');
  const sends = page.getByRole('listbox', { name: 'Các lần gửi', exact: true }).getByRole('option');
  await expect(sends).toHaveCount(2);
  await sends.first().click();
  await sends.last().click({ modifiers: ['Meta'] });
  await button(page, 'So hai response').click();
  await expect(page.getByRole('heading', { name: 'Khác nhau 3 chỗ' })).toBeVisible();
  const list = page.getByRole('list', { name: 'Những chỗ khác nhau' });
  // Lần gửi trước nằm bên trái dù trong lịch sử nó ở dưới.
  await expect(list).toContainText('"Vừa kiểm kho" thành "Đang bán chạy"');

  await page.getByRole('radio', { name: 'Một cột' }).click();
  await expect(page.getByRole('region', { name: 'So hai bản' })).toContainText('Đang bán chạy');
  await button(page, 'Tới chỗ khác kế tiếp').click();
  await button(page, 'Đổi chỗ hai bên').click();
  await expect(list).toContainText('"Đang bán chạy" thành "Vừa kiểm kho"');
});

test('trong cây: nhân bản, kéo đổi thứ tự, xóa rồi hoàn tác', async ({
  openApp,
  workspace,
  server,
}) => {
  const request = await shop(workspace, server.url, 'Tồn kho', 'stock');
  const page = await openApp();
  await send(page, 'Tồn kho');
  await button(page, 'Lưu làm ví dụ').click();
  const names = async () => {
    const { doc } = await workspace.call('item.read', { id: request });
    return doc.kind === 'request' ? doc.examples.map(({ name }) => name) : [];
  };
  await expect.poll(names).toEqual(['200 OK']);
  await tree(page, /200 OK/).click();
  await page.keyboard.press('Meta+d');
  await expect.poll(names).toHaveLength(2);
  const copy = (await names()).at(-1) ?? '';
  expect(copy).not.toBe('200 OK');
  const rows = page.getByRole('treeitem', { name: /200/ });
  await expect(rows).toHaveCount(2);
  await rows.last().dragTo(rows.first(), { targetPosition: { x: 60, y: 3 } });
  await expect.poll(names).toEqual([copy, '200 OK']);

  await expect(rows.first()).toContainText(copy);
  await rows.first().click();
  await page.keyboard.press('Meta+Backspace');
  await expect.poll(names).toEqual(['200 OK']);
  await button(page, 'Hoàn tác').last().click();
  await expect.poll(names).toEqual([copy, '200 OK']);
});

test('request chưa lưu vào collection thì ví dụ đi theo bản nháp, và ⌘Z trả lại chữ vừa sửa', async ({
  openApp,
  server,
}) => {
  let page = await openApp();
  await page.keyboard.press('Meta+t');
  await page.getByRole('combobox', { name: 'Địa chỉ' }).filter(shown).click();
  await page.keyboard.type(`${server.url}/stock`);
  await page.keyboard.press('Meta+Enter');
  await expect(page.getByText('200 OK', { exact: true }).filter(shown)).toBeVisible();
  await button(page, 'Lưu làm ví dụ').click();
  await button(page, 'Mở ví dụ').click();
  await body(page).click();
  await page.keyboard.press('Meta+Home');
  await page.keyboard.type('sửa');
  await expect(body(page)).toContainText('sửa');
  await page.keyboard.press('Meta+z');
  await expect(body(page)).not.toContainText('sửa');

  page = await openApp();
  await expect(tab(page, /200 OK/)).toBeVisible();
  await expect(body(page)).toContainText('Vừa kiểm kho');
});

test('bỏ qua một header thì khung so đứng yên ở mục đang xem, bấm phím tiếp được', async ({
  openApp,
  workspace,
  server,
}) => {
  const request = await shop(workspace, server.url, 'Tồn kho', 'stock');
  const page = await openApp();
  await send(page, 'Tồn kho');
  await button(page, 'Lưu làm ví dụ').click();
  await button(page, 'Đặt làm mốc').click();
  await expect(button(page, 'Giống mốc')).toBeVisible();
  const { doc, revision } = await workspace.call('item.read', { id: request });
  if (doc.kind !== 'request') throw new Error('không phải request');
  for (const name of ['X-Mot', 'X-Hai']) {
    doc.examples[0]?.response.headers.push(blankField({ name, value: '1' }));
  }
  await workspace.call('item.save', { id: request, doc, revision });
  await button(page, 'Khác mốc 2 chỗ').click();
  const list = page.getByRole('list', { name: 'Những chỗ khác nhau' });
  await list.getByRole('button', { name: /X-Mot/ }).click();
  const headers = page
    .getByRole('tablist', { name: 'Phần đem so' })
    .getByRole('tab', { name: /Headers/ });
  await expect(headers).toHaveAttribute('aria-selected', 'true');
  const ignore = list.getByRole('button', { name: 'Bỏ qua chỗ này' });
  await ignore.first().focus();
  await page.keyboard.press('Enter');
  await expect(list.getByRole('listitem')).toHaveCount(1);
  await expect(headers).toHaveAttribute('aria-selected', 'true');
  await expect(ignore.first()).toBeFocused();
  await page.keyboard.press('Enter');
  await expect(page.getByRole('heading', { name: 'Hai bên giống nhau' })).toBeVisible();
});

test('chép tay file của request thì sửa ví dụ ở bản chép không đụng tới bản gốc', async ({
  openApp,
  workspace,
  server,
}) => {
  const request = await shop(workspace, server.url, 'Tồn kho', 'stock');
  const { doc, revision } = await workspace.call('item.read', { id: request });
  if (doc.kind !== 'request') throw new Error('không phải request');
  doc.examples.push(exampleOf('vi-du-1', { name: 'Còn hàng' }));
  await workspace.call('item.save', { id: request, doc, revision });
  const page = await openApp();
  await tree(page, 'Kho').click();
  const folder = join(workspace.path, 'collections/kho');
  await copyFile(join(folder, 'ton-kho.yaml'), join(folder, 'z-chep.yaml'));
  await expect(tree(page, /Tồn kho/)).toHaveCount(2);
  await tree(page, /Tồn kho/)
    .last()
    .click();
  await page.keyboard.press('ArrowRight');
  await tree(page, /Còn hàng/).dblclick();
  const name = page.getByRole('textbox', { name: 'Tên ví dụ' });
  await name.fill('Của bản chép');
  await name.press('Enter');
  await page.keyboard.press('Meta+s');
  await expect
    .poll(() => readFile(join(folder, 'z-chep.yaml'), 'utf8'))
    .toContain('name: Của bản chép');
  expect(await readFile(join(folder, 'ton-kho.yaml'), 'utf8')).toContain('name: Còn hàng');
});

test('bấm liền nhiều việc với ví dụ thì việc nào cũng xong, không báo file bị sửa', async ({
  openApp,
  workspace,
  server,
}) => {
  const request = await shop(workspace, server.url, 'Tồn kho', 'stock');
  const page = await openApp();
  await send(page, 'Tồn kho');
  await button(page, 'Lưu làm ví dụ').click();
  await tree(page, /200 OK/).click();
  for (const key of ['Meta+d', 'Meta+d', 'Meta+Backspace']) await page.keyboard.press(key);
  await expect
    .poll(async () => {
      const { doc } = await workspace.call('item.read', { id: request });
      return doc.kind === 'request' ? doc.examples.map(({ name }) => name) : [];
    })
    .toEqual(['200 OK (bản sao)', '200 OK (bản sao)']);
  await expect(page.getByText('Chưa sửa được ví dụ')).toHaveCount(0);
});
