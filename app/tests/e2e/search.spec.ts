import { blankBody, blankCollection, blankField, blankRequest } from '../../src/state/blank';
import { expect, type TestWorkspace, test } from './app';
import { fillSample } from './sample';

const SCRIPT = [
  "pm.test('Trả về 200', () => {",
  '  pm.response.to.have.status(200);',
  '});',
  "console.log('gọi tiếp /v1/authors');",
].join('\n');

/** Hai request, trong đó `/v1/` nằm ở địa chỉ, body, script và ví dụ. */
async function fillOld({ add }: TestWorkspace, server: string) {
  const collection = await add({ kind: 'collection', ...blankCollection('Kho sách') });
  const books = await add(
    {
      kind: 'request',
      ...blankRequest({
        name: 'Tạo sách',
        method: 'POST',
        url: `${server}/v1/books`,
        body: { ...blankBody(), type: 'json', text: '{\n  "next": "/v1/books/2"\n}' },
        scripts: { beforeRequest: '', afterResponse: SCRIPT },
        headers: [blankField({ name: 'X-Trace', value: 'kho' })],
        examples: [
          {
            id: 'da-tao',
            name: 'Đã tạo',
            request: {
              method: 'POST',
              url: `${server}/v1/books`,
              params: [],
              pathParams: [],
              headers: [],
              body: blankBody(),
            },
            response: {
              status: 201,
              reason: 'Created',
              headers: [],
              body: '{"self": "/v1/books/9"}',
              language: 'json',
            },
          },
        ],
      }),
    },
    { parent: collection },
  );
  const authors = await add(
    { kind: 'request', ...blankRequest({ name: 'Tác giả', url: `${server}/v1/authors` }) },
    { parent: collection },
  );
  return { collection, books, authors };
}

test('tìm một đoạn địa chỉ ở mọi nơi, mở đúng dòng, thay hết rồi hoàn tác', async ({
  openApp,
  workspace,
  server,
}) => {
  const { books, authors } = await fillOld(workspace, server.url);
  const before = await workspace.call('item.read', { id: books });
  const page = await openApp();

  await page.keyboard.press('Meta+Shift+F');
  const box = page.getByRole('textbox', { name: 'Chữ cần tìm' });
  await expect(box).toBeFocused();
  await page.keyboard.type('/v1/');
  const list = page.getByRole('tree', { name: 'Kết quả' });
  await expect(page.getByText('6 chỗ trong 2 phần tử')).toBeVisible();
  await expect(list.getByText('Địa chỉ', { exact: true })).toHaveCount(2);
  await expect(list.getByText('Body · dòng 2')).toBeVisible();
  await expect(list.getByText('Ví dụ · Đã tạo · Địa chỉ')).toBeVisible();

  await list.getByText('Script sau response · dòng 4').click();
  const editor = page.locator('.cm-editor.cm-focused');
  await expect(editor).toBeVisible();
  expect(await page.evaluate(() => window.getSelection()?.toString())).toBe('/v1/');
  await expect(editor.locator('.cm-activeLine')).toContainText('gọi tiếp /v1/authors');

  await page.getByRole('button', { name: 'Mở ô thay' }).click();
  await page.getByRole('textbox', { name: 'Thay bằng' }).fill('/v2/');
  await expect(list.locator('ins').first()).toHaveText('/v2/');
  await page.getByRole('button', { name: 'Thay 6 chỗ' }).click();
  await expect(page.getByText('Đã thay 6 chỗ')).toBeVisible();
  await expect(page.getByText('2 phần tử đã ghi vào file.')).toBeVisible();
  await expect(page.getByRole('combobox', { name: 'Địa chỉ' })).toContainText('/v2/books');

  await page.getByRole('button', { name: /^Gửi/ }).first().click();
  await expect.poll(() => server.received.at(-1)?.path).toBe('/v2/books');
  expect(server.received.at(-1)?.body).toContain('/v2/books/2');

  await page.getByRole('button', { name: 'Hoàn tác' }).click();
  await expect(page.getByText('Đã hoàn tác lần thay')).toBeVisible();
  expect((await workspace.call('item.read', { id: books })).doc).toEqual(before.doc);
  expect((await workspace.call('item.read', { id: authors })).doc).toMatchObject({
    url: `${server.url}/v1/authors`,
  });
});

test('thay trong request đang sửa thì chỉ đổi bản đang sửa', async ({
  openApp,
  workspace,
  server,
}) => {
  const { authors } = await fillOld(workspace, server.url);
  const page = await openApp();
  await page.getByRole('treeitem', { name: /Kho sách/ }).click();
  await page.getByRole('treeitem', { name: /Tác giả/ }).dblclick();
  const address = page.getByRole('combobox', { name: 'Địa chỉ' });
  await address.click();
  await page.keyboard.press('Meta+ArrowRight');
  await page.keyboard.type('?old=/v1/');

  await page.keyboard.press('Meta+Shift+F');
  await page.keyboard.type('/v1/');
  await expect(page.getByText('7 chỗ trong 2 phần tử')).toBeVisible();
  await page.getByRole('button', { name: 'Mở ô thay' }).click();
  await page.getByRole('textbox', { name: 'Thay bằng' }).fill('/v2/');
  await page.getByRole('checkbox', { name: 'Thay trong Tạo sách' }).click();
  await page.getByRole('button', { name: 'Thay 2 chỗ' }).click();
  await expect(page.getByText(/1 phần tử đang có thay đổi chưa lưu/)).toBeVisible();
  await expect(address).toContainText('/v2/authors');
  expect((await workspace.call('item.read', { id: authors })).doc).toMatchObject({
    url: `${server.url}/v1/authors`,
  });
});

test('giá trị bí mật không bao giờ là kết quả', async ({ openApp, workspace, server }) => {
  const { login } = await fillSample(workspace, server.url);
  const { doc, revision } = await workspace.call('item.read', { id: login });
  await workspace.call('item.save', {
    id: login,
    revision,
    doc: { ...doc, auth: { type: 'bearer', token: 'khoa-ghi-thang' } } as never,
  });
  const page = await openApp();
  await page.keyboard.press('Meta+Shift+F');
  await page.keyboard.type('bi-mat-1');
  await expect(page.getByText('Không tìm thấy gì khớp')).toBeVisible();

  await page.keyboard.press('Meta+a');
  await page.keyboard.type('ghi-thang');
  await expect(page.getByText('Có khớp trong ô bí mật')).toBeVisible();
  await expect(page.getByText('khoa-ghi-thang')).toHaveCount(0);
});

test('tìm trong một folder, mở từ menu của cây, đi trong danh sách bằng phím', async ({
  openApp,
  workspace,
  server,
}) => {
  await fillSample(workspace, server.url);
  const page = await openApp();
  await page.getByRole('treeitem', { name: /API cửa hàng/ }).click();
  await page.getByRole('treeitem', { name: /^Sách/ }).click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Tìm trong folder này' }).click();
  await expect(page.getByText('Chỉ trong Sách')).toBeVisible();
  await page.keyboard.type('danh sach');
  await expect(page.getByText('1 chỗ trong 1 phần tử')).toBeVisible();
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('Enter');
  await expect(page.getByRole('tab', { name: /Danh sách sách/ })).toBeVisible();
  await expect(page.getByRole('textbox', { name: 'Chữ cần tìm' })).toBeFocused();

  await page.getByRole('button', { name: 'Tìm trong cả workspace' }).click();
  await expect(page.getByText('Chỉ trong Sách')).toHaveCount(0);
});
