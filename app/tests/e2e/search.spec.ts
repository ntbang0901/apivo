import {
  blankBody,
  blankCollection,
  blankEnvironment,
  blankField,
  blankPart,
  blankRequest,
} from '../../src/state/blank';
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
              base64: false,
              cut: false,
              language: 'json',
            },
            baseline: false,
            rules: { ignored: [], anyOrder: false, key: '', keyOrder: false },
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

test('mở đúng chỗ kể cả nhãn, file gửi kèm và dòng nằm sâu trong ô', async ({
  openApp,
  workspace: { add },
}) => {
  const lines = Array.from({ length: 60 }, (_, index) => `dòng ${index}`);
  lines[50] = 'dòng 50 có khóa sâu';
  const variable = blankField({ name: 'dài', value: lines.join('\n') });
  await add({
    kind: 'environment',
    ...blankEnvironment('Máy tôi'),
    description: 'server khóa thử',
    variables: [{ ...variable, secret: false }],
  });
  const collection = await add({
    kind: 'collection',
    ...blankCollection('Kho'),
    tags: ['khóa nhãn'],
  });
  const request = (name: string, body: Partial<ReturnType<typeof blankBody>>) =>
    add(
      { kind: 'request', ...blankRequest({ name, url: '/', body: { ...blankBody(), ...body } }) },
      { parent: collection },
    );
  await request('Từ Windows', { type: 'json', text: '{\r\n"a": 1,\r\n"b": "khóa windows"\r\n}' });
  await request('Gửi ảnh', {
    type: 'multipart',
    parts: [{ ...blankPart(), name: 'ảnh', type: 'file', files: ['ảnh/khóa tệp.png'] }],
  });
  const page = await openApp();
  await page.keyboard.press('Meta+Shift+F');
  const box = page.getByRole('textbox', { name: 'Chữ cần tìm' });
  const open = async (text: string) => {
    await box.fill(text);
    await page.locator('mark').getByText(text, { exact: true }).click();
  };
  const isFlashing = (one: ReturnType<typeof page.locator>) =>
    expect.poll(() => one.evaluate((element) => element.getAnimations().length)).toBeGreaterThan(0);

  await open('khóa sâu');
  const value = page.getByRole('combobox', { name: 'Giá trị, dòng 1' });
  await expect(value).toBeFocused();
  expect(await value.evaluate((field) => field.scrollTop)).toBeGreaterThan(500);
  await open('khóa thử');
  await expect(page.getByRole('textbox', { name: 'Mô tả', exact: true })).toBeFocused();
  await open('khóa windows');
  await expect(page.locator('.cm-editor.cm-focused')).toBeVisible();
  expect(await page.evaluate(() => window.getSelection()?.toString())).toBe('khóa windows');
  await open('khóa nhãn');
  await isFlashing(page.getByText('khóa nhãn', { exact: true }).last());
  await open('khóa tệp');
  await isFlashing(page.getByTitle('ảnh/khóa tệp.png'));
});

test('thay hết chỉ bằng bàn phím, sửa tiếp rồi mới hoàn tác thì chữ mới còn nguyên', async ({
  openApp,
  workspace,
  server,
}) => {
  const { books, authors } = await fillOld(workspace, server.url);
  const page = await openApp();
  await page.keyboard.press('Meta+Shift+H');
  await page.keyboard.type('/v1/authors');
  await expect(page.getByText('2 chỗ trong 2 phần tử')).toBeVisible();
  await page.keyboard.press('Tab');
  await page.keyboard.type('/v2/authors');
  await expect(page.getByRole('button', { name: 'Thay 2 chỗ' })).toBeEnabled();
  await page.keyboard.press('Meta+k');
  await page.keyboard.type('thay moi cho');
  await page.keyboard.press('Enter');
  await expect(page.getByText('Đã thay 2 chỗ')).toBeVisible();

  await page.keyboard.press('Meta+k');
  await page.keyboard.type('tac gia');
  await page.keyboard.press('Enter');
  const address = page.getByRole('combobox', { name: 'Địa chỉ' });
  await expect(address).toContainText('/v2/authors');
  await address.click();
  await page.keyboard.press('Meta+ArrowRight');
  await page.keyboard.type('/moi');
  await page.getByRole('button', { name: 'Hoàn tác' }).click();
  await expect(page.getByText(/^Tác giả sẽ giữ nguyên như bây giờ/)).toBeVisible();
  await page.getByRole('button', { name: 'Hoàn tác phần còn lại' }).click();
  await expect(page.getByText('Đã hoàn tác lần thay')).toBeVisible();
  await expect(address).toContainText('/v2/authors/moi');
  await expect(page.getByText(/sửa ở ngoài app/)).toHaveCount(0);
  const urlOf = async (id: string) => (await workspace.call('item.read', { id })).doc;
  expect(await urlOf(authors)).toMatchObject({ url: `${server.url}/v2/authors` });
  expect(JSON.stringify(await urlOf(books))).toContain('/v1/authors');
});
