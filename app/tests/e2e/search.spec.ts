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

/** Two requests with `/v1/` in address, body, scripts and examples. */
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

test('find a piece of address everywhere, open the right line, replace all then undo', async ({
  openApp,
  workspace,
  server,
}) => {
  const { books, authors } = await fillOld(workspace, server.url);
  const before = await workspace.call('item.read', { id: books });
  const page = await openApp();

  await page.keyboard.press('Meta+Shift+F');
  const box = page.getByRole('textbox', { name: 'Text to find' });
  await expect(box).toBeFocused();
  await page.keyboard.type('/v1/');
  const list = page.getByRole('tree', { name: 'Results' });
  await expect(page.getByText('6 matches in 2 items')).toBeVisible();
  await expect(list.getByText('URL', { exact: true })).toHaveCount(2);
  await expect(list.getByText('Body · line 2')).toBeVisible();
  await expect(list.getByText('Example · Đã tạo · URL')).toBeVisible();

  await list.getByText('Post-response script · line 4').click();
  const editor = page.locator('.cm-editor.cm-focused');
  await expect(editor).toBeVisible();
  expect(await page.evaluate(() => window.getSelection()?.toString())).toBe('/v1/');
  await expect(editor.locator('.cm-activeLine')).toContainText('gọi tiếp /v1/authors');

  await page.getByRole('button', { name: 'Show the replace field' }).click();
  await page.getByRole('textbox', { name: 'Replace with' }).fill('/v2/');
  await expect(list.locator('ins').first()).toHaveText('/v2/');
  await page.getByRole('button', { name: 'Replace 6 matches' }).click();
  await expect(page.getByText('Replaced 6')).toBeVisible();
  await expect(page.getByText('2 items written to file.')).toBeVisible();
  await expect(page.getByRole('combobox', { name: 'URL' })).toContainText('/v2/books');

  await page.getByRole('button', { name: 'Send', exact: true }).first().click();
  await expect.poll(() => server.received.at(-1)?.path).toBe('/v2/books');
  expect(server.received.at(-1)?.body).toContain('/v2/books/2');

  await page.getByRole('button', { name: 'Undo' }).click();
  await expect(page.getByText('Replace undone')).toBeVisible();
  expect((await workspace.call('item.read', { id: books })).doc).toEqual(before.doc);
  expect((await workspace.call('item.read', { id: authors })).doc).toMatchObject({
    url: `${server.url}/v1/authors`,
  });
});

test('replacing in a request being edited only changes the edit', async ({
  openApp,
  workspace,
  server,
}) => {
  const { authors } = await fillOld(workspace, server.url);
  const page = await openApp();
  await page.getByRole('treeitem', { name: /Kho sách/ }).click();
  await page.getByRole('treeitem', { name: /Tác giả/ }).dblclick();
  const address = page.getByRole('combobox', { name: 'URL' });
  await address.click();
  await page.keyboard.press('Meta+ArrowRight');
  await page.keyboard.type('?old=/v1/');

  await page.keyboard.press('Meta+Shift+F');
  await page.keyboard.type('/v1/');
  await expect(page.getByText('7 matches in 2 items')).toBeVisible();
  await page.getByRole('button', { name: 'Show the replace field' }).click();
  await page.getByRole('textbox', { name: 'Replace with' }).fill('/v2/');
  await page.getByRole('checkbox', { name: 'Replace in Tạo sách' }).click();
  await page.getByRole('button', { name: 'Replace 2 matches' }).click();
  await expect(page.getByText(/has unsaved changes, save when/)).toBeVisible();
  await expect(address).toContainText('/v2/authors');
  expect((await workspace.call('item.read', { id: authors })).doc).toMatchObject({
    url: `${server.url}/v1/authors`,
  });
});

test('secret values are never results', async ({ openApp, workspace, server }) => {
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
  await expect(page.getByText('Nothing matches')).toBeVisible();

  await page.keyboard.press('Meta+a');
  await page.keyboard.type('ghi-thang');
  await expect(page.getByText('Matches in a secret field')).toBeVisible();
  await expect(page.getByText('khoa-ghi-thang')).toHaveCount(0);
});

test('search within a folder, opened from the tree menu, moving through the list by key', async ({
  openApp,
  workspace,
  server,
}) => {
  await fillSample(workspace, server.url);
  const page = await openApp();
  await page.getByRole('treeitem', { name: /API cửa hàng/ }).click();
  await page.getByRole('treeitem', { name: /^Sách/ }).click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Search this folder' }).click();
  await expect(page.getByText('Only in Sách')).toBeVisible();
  await page.keyboard.type('danh sach');
  await expect(page.getByText('1 match in 1 item')).toBeVisible();
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('Enter');
  await expect(page.getByRole('tab', { name: /Danh sách sách/ })).toBeVisible();
  await expect(page.getByRole('textbox', { name: 'Text to find' })).toBeFocused();

  await page.getByRole('button', { name: 'Search the whole workspace' }).click();
  await expect(page.getByText('Only in Sách')).toHaveCount(0);
});

test('opens the right place including tags, attached files and lines deep in a field', async ({
  openApp,
  workspace: { add },
}) => {
  const lines = Array.from({ length: 60 }, (_, index) => `line ${index}`);
  lines[50] = 'line 50 có khóa sâu';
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
  const box = page.getByRole('textbox', { name: 'Text to find' });
  const open = async (text: string) => {
    await box.fill(text);
    await page.locator('mark').getByText(text, { exact: true }).click();
  };
  const isFlashing = (one: ReturnType<typeof page.locator>) =>
    expect.poll(() => one.evaluate((element) => element.getAnimations().length)).toBeGreaterThan(0);

  await open('khóa sâu');
  const value = page.getByRole('combobox', { name: 'Value, row 1' });
  await expect(value).toBeFocused();
  expect(await value.evaluate((field) => field.scrollTop)).toBeGreaterThan(500);
  await open('khóa thử');
  await expect(page.getByRole('textbox', { name: 'Description', exact: true })).toBeFocused();
  await open('khóa windows');
  await expect(page.locator('.cm-editor.cm-focused')).toBeVisible();
  expect(await page.evaluate(() => window.getSelection()?.toString())).toBe('khóa windows');
  await open('khóa nhãn');
  await isFlashing(page.getByText('khóa nhãn', { exact: true }).last());
  await open('khóa tệp');
  await isFlashing(page.getByTitle('ảnh/khóa tệp.png'));
});

test('replace all by keyboard, edit more, then undo keeps the new text', async ({
  openApp,
  workspace,
  server,
}) => {
  const { books, authors } = await fillOld(workspace, server.url);
  const page = await openApp();
  await page.keyboard.press('Meta+Shift+H');
  await page.keyboard.type('/v1/authors');
  await expect(page.getByText('2 matches in 2 items')).toBeVisible();
  await page.keyboard.press('Tab');
  await page.keyboard.type('/v2/authors');
  await expect(page.getByRole('button', { name: 'Replace 2 matches' })).toBeEnabled();
  await page.keyboard.press('Meta+k');
  await page.keyboard.type('replace every chosen');
  await page.keyboard.press('Enter');
  await expect(page.getByText('Replaced 2 matches')).toBeVisible();

  await page.keyboard.press('Meta+k');
  await page.keyboard.type('tac gia');
  await page.keyboard.press('Enter');
  const address = page.getByRole('combobox', { name: 'URL' });
  await expect(address).toContainText('/v2/authors');
  await address.click();
  await page.keyboard.press('Meta+ArrowRight');
  await page.keyboard.type('/moi');
  await page.getByRole('button', { name: 'Undo' }).click();
  await expect(page.getByText(/^Tác giả will stay as they are now/)).toBeVisible();
  await page.getByRole('button', { name: 'Undo the rest' }).click();
  await expect(page.getByText('Replace undone')).toBeVisible();
  await expect(address).toContainText('/v2/authors/moi');
  await expect(page.getByText(/changed outside the app/)).toHaveCount(0);
  const urlOf = async (id: string) => (await workspace.call('item.read', { id })).doc;
  expect(await urlOf(authors)).toMatchObject({ url: `${server.url}/v2/authors` });
  expect(JSON.stringify(await urlOf(books))).toContain('/v1/authors');
});
