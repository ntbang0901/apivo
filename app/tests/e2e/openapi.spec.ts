import { mkdir, readdir, readFile, writeFile } from 'node:fs/promises';
import { dirname, join } from 'node:path';
import type { Page } from '@playwright/test';
import { expect, test } from './app';

const SHOP = `openapi: 3.1.0
info: { title: Cửa hàng 📚, version: '1' }
servers: [{ url: / }]
security: [{ khóa: [] }]
tags: [{ name: Sách, description: 'Mọi thứ về **sách**' }]
paths:
  /books:
    get:
      tags: [Sách]
      summary: Danh sách sách
      parameters: [{ name: page, in: query, schema: { type: integer, minimum: 1 } }]
    post:
      tags: [Sách]
      summary: Thêm sách
      parameters: [{ name: X-Kho, in: header, required: true, example: Hà Nội }]
      requestBody:
        content:
          application/json:
            schema:
              type: object
              required: [title, price]
              properties:
                id: { type: integer, readOnly: true }
                title: { type: string, example: Dế Mèn 🦗 }
                price: { type: integer, minimum: 45000 }
                format: { enum: [bìa mềm, bìa cứng] }
  /books/{id}:
    get:
      tags: [Đọc]
      summary: Một cuốn
      parameters: [{ name: id, in: path, required: true, example: 7 }]
components:
  securitySchemes: { khóa: { type: http, scheme: bearer } }
`;

const tree = (page: Page, name: string | RegExp) => page.getByRole('treeitem', { name });
const preview = (page: Page) => page.getByRole('dialog', { name: 'Preview import' });

async function paste(page: Page, text: string): Promise<void> {
  await page.keyboard.press('Meta+o');
  const input = page.getByRole('textbox', { name: /Or paste/ });
  await expect(input).toBeFocused();
  await input.fill(text);
}

test('import a spec from a web address, fill the token and send a request', async ({
  openApp,
  workspace,
  server,
}) => {
  server.files.set('/docs/shop.yaml', SHOP);
  const page = await openApp();
  await paste(page, `${server.url}/docs/shop.yaml`);
  await page.keyboard.press('Enter');
  await expect(preview(page).getByText('1 collection, 2 folders, 3 requests')).toBeVisible();
  await preview(page).getByRole('combobox', { name: 'Folders' }).click();
  await page.getByRole('option', { name: 'By URL' }).click();
  await expect(preview(page).getByText('1 collection, 3 request')).toBeVisible();
  await preview(page).getByRole('combobox', { name: 'Folders' }).click();
  await page.getByRole('option', { name: 'By tag' }).click();
  await expect(preview(page).getByText('1 collection, 2 folders, 3 requests')).toBeVisible();
  await preview(page).getByRole('button', { name: 'Import 1 collection' }).click();

  await tree(page, /Cửa hàng 📚/).dblclick();
  await page.getByRole('tab', { name: /^Variables/ }).click();
  const table = page.getByRole('table', { name: 'Variables' });
  await expect(table.getByRole('combobox', { name: 'Name, row 1' })).toHaveText('baseUrl');
  await table.getByRole('textbox', { name: 'Secret value, row 2' }).click();
  await page.keyboard.type('ve-vao-cua');
  await page.keyboard.press('Meta+s');
  await expect(page.getByRole('button', { name: 'Save', exact: true })).toBeDisabled();

  await tree(page, /Sách/).last().click();
  await tree(page, /Thêm sách/).dblclick();
  await page.getByRole('button', { name: 'Send', exact: true }).click();
  await expect(page.getByText('201 Created')).toBeVisible();
  const sent = server.received.at(-1);
  expect(sent).toMatchObject({ method: 'POST', path: '/books' });
  expect(sent?.headers).toMatchObject({
    authorization: 'Bearer ve-vao-cua',
    'content-type': 'application/json',
  });
  expect(JSON.parse(sent?.body ?? '')).toEqual({
    title: 'Dế Mèn 🦗',
    price: 45000,
    format: 'bìa mềm',
  });
  const names = await readdir(workspace.path, { recursive: true });
  const texts = names
    .filter((name) => name.endsWith('.yaml'))
    .map((name) => readFile(join(workspace.path, name), 'utf8'));
  expect((await Promise.all(texts)).join('\n')).not.toContain('ve-vao-cua');
});

test('import a spec folder of several files referring to each other', async ({
  openApp,
  bridge,
  server,
}) => {
  const folder = join(bridge.folder, 'dac-ta');
  const files = {
    'openapi.yaml': `openapi: 3.0.3
info: { title: Kho }
servers: [{ url: '${server.url}' }]
paths:
  /echo: { $ref: paths/echo.yaml }
`,
    'paths/echo.yaml': `post:
  summary: Ghi kho
  requestBody:
    content: { application/json: { schema: { $ref: '../models/item.json' } } }
`,
    'models/item.json':
      '{ "type": "object", "properties": { "cha": { "$ref": "#/definitions/Tên" } }, "definitions": { "Tên": { "example": "Kệ số 1" } } }',
  };
  for (const [name, text] of Object.entries(files)) {
    await mkdir(dirname(join(folder, name)), { recursive: true });
    await writeFile(join(folder, name), text);
  }
  const page = await openApp();
  await paste(page, folder);
  await page.keyboard.press('Enter');
  await expect(preview(page).getByText('1 collection, 1 request')).toBeVisible();
  await preview(page).getByRole('button', { name: 'Import 1 collection' }).click();
  await tree(page, /Ghi kho/).dblclick();
  await page.getByRole('button', { name: 'Send', exact: true }).click();
  await expect(page.getByText('200 OK')).toBeVisible();
  expect(JSON.parse(server.received.at(-1)?.body ?? '')).toEqual({ cha: 'Kệ số 1' });
});

test('one broken spot in a spec is reported at its line, and the rest still imports', async ({
  openApp,
  server,
}) => {
  const page = await openApp();
  const broken = SHOP.replace('servers: [{ url: / }]', `servers: [{ url: '${server.url}' }]`);
  const text = broken.replace('/books/{id}:\n    get:', '/books/{id}:\n    get: hỏng\n    put:');
  const line = text.split('\n').findIndex((one) => one.includes('hỏng')) + 1;
  await paste(page, text);
  const notes = preview(page).getByRole('region', { name: /review/ });
  await expect(notes).toContainText(`line ${line}`);
  await preview(page).getByRole('button', { name: 'Import 1 collection' }).click();
  await page.getByRole('button', { name: 'Done' }).click();
  await tree(page, /Sách/).last().click();
  await tree(page, /Danh sách sách/).dblclick();
  await page.getByRole('button', { name: 'Send', exact: true }).click();
  await expect(page.getByText('200 OK')).toBeVisible();
});
