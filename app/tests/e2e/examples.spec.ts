import { readdir, readFile, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import { blankCollection, blankField, blankRequest } from '../../src/state/blank';
import { exampleOf } from '../examples';
import { expect, type TestWorkspace, test } from './app';

const shown = { visible: true } as const;
const tree = (page: Page, name: string | RegExp) => page.getByRole('treeitem', { name });
const tab = (page: Page, name: string | RegExp) =>
  page.getByRole('tablist', { name: 'Tabs' }).getByRole('tab', { name });
const body = (page: Page) =>
  page.getByRole('textbox', { name: 'Response body of the example' }).filter(shown);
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
  await expect(page.getByRole('textbox', { name: 'Request name' })).toHaveValue(name);
  await page.keyboard.press('Meta+Enter');
  await expect(page.getByText('200 OK', { exact: true }).filter(shown)).toBeVisible();
}

/** All the text in the workspace's files. */
async function filesOf(folder: string): Promise<string> {
  const entries = await readdir(folder, { recursive: true, withFileTypes: true });
  const files = entries.filter((entry) => entry.isFile());
  const texts = files.map((entry) => readFile(join(entry.parentPath, entry.name), 'utf8'));
  return (await Promise.all(texts)).join('\n');
}

test('save a response as an example, edit and save, still there after reload, and Try sends it', async ({
  openApp,
  workspace,
  server,
}) => {
  await shop(workspace, server.url, 'Tồn kho', 'stock');
  let page = await openApp();
  await send(page, 'Tồn kho');
  await page.keyboard.press('Meta+Shift+e');
  await expect(page.getByText('Example saved')).toBeVisible();
  await expect(tree(page, /200 OK/)).toBeVisible();

  const name = page.getByRole('textbox', { name: 'Example name' }).filter(shown);
  await expect(name).toHaveValue('200 OK');
  await name.fill('Còn hàng');
  await name.press('Enter');
  await tree(page, /Còn hàng/).click();
  await expect(tab(page, /Còn hàng/)).toHaveAttribute('aria-selected', 'true');
  await expect(page.getByRole('combobox', { name: 'URL in the example' }).filter(shown)).toHaveText(
    '{{host}}/stock',
  );
  await expect(body(page)).toContainText('Vừa kiểm kho');

  await body(page).click();
  await page.keyboard.press('Meta+a');
  await page.keyboard.type('{ "trống": true }');
  const saveButton = button(page, 'Save');
  await expect(saveButton).toBeEnabled();
  await page.keyboard.press('Meta+s');
  await expect(saveButton).toBeDisabled();

  page = await openApp();
  await expect(tab(page, /Còn hàng/)).toHaveAttribute('aria-selected', 'true');
  await expect(body(page)).toContainText('"trống": true');
  await expect(tree(page, /Còn hàng/)).toBeVisible();

  const before = server.received.length;
  await button(page, 'Try it').click();
  await expect(page.getByRole('textbox', { name: 'Request name' }).filter(shown)).toHaveValue(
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

test('tokens and cookies in the response stay out of workspace files', async ({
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
  await button(page, 'Save as example').click();
  await expect(page.getByText(/Masked \d+ secret values?/)).toBeVisible();
  const { doc } = await workspace.call('item.read', { id: request });
  expect(doc.kind === 'request' && doc.examples).toHaveLength(1);
  const files = await filesOf(workspace.path);
  expect(files).toContain('200 OK');
  expect(files).not.toContain('abc123');
  expect(files).not.toContain('s-1');
});

test('write an example by hand and view it in the response pane without sending', async ({
  openApp,
  workspace,
  server,
}) => {
  await shop(workspace, server.url, 'Sách mới', 'books');
  const page = await openApp();
  await tree(page, 'Kho').click();
  await tree(page, /Sách mới/).click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Add an empty example' }).click();
  await expect(tab(page, /New example/)).toHaveAttribute('aria-selected', 'true');
  const status = page.getByRole('combobox', { name: 'Status of the example' });
  await status.fill('404');
  await status.press('Enter');
  await expect(status).toHaveValue('404 Not Found');
  await body(page).click();
  await page.keyboard.type('{"lỗi":"Hết sách"}');
  await button(page, 'Format').click();
  await expect(body(page).locator('.cm-line')).toHaveCount(3);
  await page.keyboard.press('Meta+s');
  await expect(button(page, 'Save')).toBeDisabled();

  await tree(page, /Sách mới/).click();
  await button(page, 'View example “New example”').click();
  await expect(
    page.getByText('This is the example “New example”. The request has not been sent'),
  ).toBeVisible();
  await expect(page.getByText('404 Not Found', { exact: true }).filter(shown)).toBeVisible();
  await expect(page.getByText('Hết sách').filter(shown)).toBeVisible();
  expect(server.received).toHaveLength(0);
});

test('a search result in an example opens the right field', async ({
  openApp,
  workspace,
  server,
}) => {
  await shop(workspace, server.url, 'Tồn kho', 'stock');
  const page = await openApp();
  await send(page, 'Tồn kho');
  await button(page, 'Save as example').click();
  await expect(tree(page, /200 OK/)).toBeVisible();
  await page.keyboard.press('Meta+Shift+f');
  await page.keyboard.type('Vừa kiểm kho');
  await page.getByRole('treeitem', { name: /Example · 200 OK · Body/ }).click();
  await expect(tab(page, /200 OK/)).toHaveAttribute('aria-selected', 'true');
  await expect
    .poll(() => page.evaluate(() => String(document.getSelection())))
    .toBe('Vừa kiểm kho');
});

test('set a baseline, the server changes data, differences are counted and recounted after ignoring one', async ({
  openApp,
  workspace,
  server,
}) => {
  const request = await shop(workspace, server.url, 'Tồn kho', 'stock');
  const page = await openApp();
  await send(page, 'Tồn kho');
  await button(page, 'Save as example').click();
  await button(page, 'Set as baseline').click();
  await expect(button(page, 'Matches baseline')).toBeVisible();

  await page.keyboard.press('Meta+Enter');
  await button(page, '3 differences from baseline').click();
  await expect(tab(page, /Compare: Tồn kho/)).toHaveAttribute('aria-selected', 'true');
  const list = page.getByRole('list', { name: 'Differences' });
  await expect(list.getByRole('listitem')).toHaveCount(3);
  await expect(page.getByRole('heading', { name: '3 differences' })).toBeVisible();
  const left = list.getByRole('listitem').filter({ hasText: '$.items[0].left' });
  await expect(left).toContainText('5 became 4');
  await left.getByRole('button', { name: /items/ }).click();
  await expect(page.getByRole('region', { name: 'Compare versions' })).toContainText(
    'Vừa kiểm kho',
  );

  await left.getByRole('button', { name: 'Ignore this' }).click();
  await page.getByRole('menuitem', { name: 'Ignore $.items[*].left' }).click();
  await expect(page.getByRole('heading', { name: '2 differences' })).toBeVisible();
  const { doc } = await workspace.call('item.read', { id: request });
  expect(doc.kind === 'request' && doc.examples[0]?.rules.ignored).toEqual(['$.items[*].left']);

  await tab(page, /GET/).click();
  await page.keyboard.press('Meta+Enter');
  await expect.poll(() => server.received.length).toBe(3);
  await expect(button(page, '2 differences from baseline')).toBeVisible();
});

test('select two sends in history and compare the responses', async ({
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
  const sends = page.getByRole('listbox', { name: 'Sends', exact: true }).getByRole('option');
  await expect(sends).toHaveCount(2);
  await sends.first().click();
  await sends.last().click({ modifiers: ['Meta'] });
  await button(page, 'Compare two responses').click();
  await expect(page.getByRole('heading', { name: '3 differences' })).toBeVisible();
  const list = page.getByRole('list', { name: 'Differences' });
  // The earlier send is on the left although in history it is below.
  await expect(list).toContainText('"Vừa kiểm kho" became "Đang bán chạy"');

  await page.getByRole('radio', { name: 'One column' }).click();
  await expect(page.getByRole('region', { name: 'Compare versions' })).toContainText(
    'Đang bán chạy',
  );
  await button(page, 'Next difference').click();
  await button(page, 'Swap sides').click();
  await expect(list).toContainText('"Đang bán chạy" became "Vừa kiểm kho"');
});

test('in the tree: duplicate, drag to reorder, delete and undo', async ({
  openApp,
  workspace,
  server,
}) => {
  const request = await shop(workspace, server.url, 'Tồn kho', 'stock');
  const page = await openApp();
  await send(page, 'Tồn kho');
  await button(page, 'Save as example').click();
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
  await button(page, 'Undo').last().click();
  await expect.poll(names).toEqual([copy, '200 OK']);
});

test('a request not yet in a collection keeps its examples with the draft, and ⌘Z restores the edit', async ({
  openApp,
  server,
}) => {
  let page = await openApp();
  await page.keyboard.press('Meta+t');
  await page.getByRole('combobox', { name: 'URL' }).filter(shown).click();
  await page.keyboard.type(`${server.url}/stock`);
  await page.keyboard.press('Meta+Enter');
  await expect(page.getByText('200 OK', { exact: true }).filter(shown)).toBeVisible();
  await button(page, 'Save as example').click();
  await button(page, 'Open example').click();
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

test('ignoring a header keeps the comparison on the viewed section, and keys keep working', async ({
  openApp,
  workspace,
  server,
}) => {
  const request = await shop(workspace, server.url, 'Tồn kho', 'stock');
  const page = await openApp();
  await send(page, 'Tồn kho');
  await button(page, 'Save as example').click();
  await button(page, 'Set as baseline').click();
  await expect(button(page, 'Matches baseline')).toBeVisible();
  const { doc, revision } = await workspace.call('item.read', { id: request });
  if (doc.kind !== 'request') throw new Error('not a request');
  for (const name of ['X-Mot', 'X-Hai']) {
    doc.examples[0]?.response.headers.push(blankField({ name, value: '1' }));
  }
  await workspace.call('item.save', { id: request, doc, revision });
  await button(page, '2 differences from baseline').click();
  const list = page.getByRole('list', { name: 'Differences' });
  await list.getByRole('button', { name: /X-Mot/ }).click();
  const headers = page
    .getByRole('tablist', { name: 'Compared parts' })
    .getByRole('tab', { name: /Headers/ });
  await expect(headers).toHaveAttribute('aria-selected', 'true');
  const ignore = list.getByRole('button', { name: 'Ignore this' });
  await ignore.first().focus();
  await page.keyboard.press('Enter');
  await expect(list.getByRole('listitem')).toHaveCount(1);
  await expect(headers).toHaveAttribute('aria-selected', 'true');
  await expect(ignore.first()).toBeFocused();
  await page.keyboard.press('Enter');
  await expect(page.getByRole('heading', { name: 'Both sides match' })).toBeVisible();
});

test("copying a request's file by hand, editing the copy's example leaves the original alone", async ({
  openApp,
  workspace,
  server,
}) => {
  const request = await shop(workspace, server.url, 'Tồn kho', 'stock');
  const { doc, revision } = await workspace.call('item.read', { id: request });
  if (doc.kind !== 'request') throw new Error('not a request');
  doc.examples.push(exampleOf('vi-du-1', { name: 'Còn hàng' }));
  await workspace.call('item.save', { id: request, doc, revision });
  const page = await openApp();
  await tree(page, 'Kho').click();
  const folder = join(workspace.path, 'collections/kho');
  const text = await readFile(join(folder, 'ton-kho.yaml'), 'utf8');
  // Two files of equal order sort by ID, and the ID of the original is random.
  await writeFile(join(folder, 'z-chep.yaml'), text.replace(/^order: \d+$/m, 'order: 2000'));
  await expect(tree(page, /Tồn kho/)).toHaveCount(2);
  await tree(page, /Tồn kho/)
    .last()
    .click();
  await page.keyboard.press('ArrowRight');
  await tree(page, /Còn hàng/).dblclick();
  const name = page.getByRole('textbox', { name: 'Example name' });
  await name.fill('Của bản chép');
  await name.press('Enter');
  await page.keyboard.press('Meta+s');
  await expect
    .poll(() => readFile(join(folder, 'z-chep.yaml'), 'utf8'))
    .toContain('name: Của bản chép');
  expect(await readFile(join(folder, 'ton-kho.yaml'), 'utf8')).toContain('name: Còn hàng');
});

test('several example actions in a row all finish, with no report of an edited file', async ({
  openApp,
  workspace,
  server,
}) => {
  const request = await shop(workspace, server.url, 'Tồn kho', 'stock');
  const page = await openApp();
  await send(page, 'Tồn kho');
  await button(page, 'Save as example').click();
  await tree(page, /200 OK/).click();
  for (const key of ['Meta+d', 'Meta+d', 'Meta+Backspace']) await page.keyboard.press(key);
  await expect
    .poll(async () => {
      const { doc } = await workspace.call('item.read', { id: request });
      return doc.kind === 'request' ? doc.examples.map(({ name }) => name) : [];
    })
    .toEqual(['200 OK (copy)', '200 OK (copy)']);
  await expect(page.getByText("Couldn't change the example")).toHaveCount(0);
});
