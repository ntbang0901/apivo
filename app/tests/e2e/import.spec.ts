import { mkdir, readdir, readFile, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import { expect, type TestWorkspace, test } from './app';
import { localEnvironment, shopCollection, zip } from './postman';
import { fillSample } from './sample';

/** All text in the workspace, to be sure secret values are in no file. */
async function everyFile({ path }: TestWorkspace): Promise<string> {
  const entries = await readdir(path, { recursive: true, withFileTypes: true });
  const texts = entries
    .filter((entry) => entry.isFile())
    .map((entry) => readFile(join(entry.parentPath, entry.name), 'utf8'));
  return (await Promise.all(texts)).join('\n');
}

/** Answers the path dialog, which replaces the file picker when the app runs in a browser. */
async function givePath(page: Page, path: string): Promise<void> {
  await page.getByRole('textbox', { name: 'Full path' }).fill(path);
  await page.keyboard.press('Enter');
}

async function pick(page: Page, path: string): Promise<void> {
  await page.keyboard.press('Meta+o');
  await page.getByRole('button', { name: 'Choose files', exact: true }).click();
  await givePath(page, path);
}

async function dropFiles(page: Page, files: Record<string, string>): Promise<void> {
  const data = await page.evaluateHandle((all) => {
    const transfer = new DataTransfer();
    for (const [name, content] of Object.entries(all)) {
      transfer.items.add(new File([content], name));
    }
    return transfer;
  }, files);
  const place = '[role="tabpanel"], [role="tablist"]';
  await page.locator(place).first().dispatchEvent('dragover', { dataTransfer: data });
  await expect(page.getByText('Drop to import')).toBeVisible();
  await page.locator(place).first().dispatchEvent('drop', { dataTransfer: data });
}

const tree = (page: Page, name: string | RegExp) => page.getByRole('treeitem', { name });

test('import a Postman collection and send a request in it', async ({
  openApp,
  workspace,
  bridge,
  server,
}) => {
  const file = join(bridge.folder, 'cua-hang.postman_collection.json');
  await writeFile(file, JSON.stringify(shopCollection(server.url)));
  const page = await openApp();
  await pick(page, file);

  const preview = page.getByRole('dialog', { name: 'Preview import' });
  await expect(
    preview.getByText('1 collection, 1 folder, 2 requests, 1 example, 2 variables'),
  ).toBeVisible();
  await preview.getByRole('button', { name: 'Import 1 collection' }).click();
  await expect(preview).toBeHidden();
  await expect(page.getByText('Imported “Cửa hàng 😀”')).toBeVisible();

  await tree(page, /^Sách/).click();
  await tree(page, /Danh sách sách/).dblclick();
  await page.getByRole('button', { name: 'Send', exact: true }).click();
  await expect(page.getByText('200 OK')).toBeVisible();
  expect(server.received.at(-1)?.headers['x-khoa']).toBe('gia-tri-that');
  const texts = await everyFile(workspace);
  expect(texts).toContain('khoa');
  expect(texts).toContain('Có hai cuốn');
  expect(texts).not.toContain('gia-tri-that');
});

test('first run of the app: move from Postman and send a request', async ({
  bridge,
  server,
  page,
}) => {
  const file = join(bridge.folder, 'cua-hang.postman_collection.json');
  await writeFile(file, JSON.stringify(shopCollection(server.url)));
  await page.goto(bridge.url);
  await page.getByRole('button', { name: 'Migrate from Postman…' }).click();
  await expect(page.getByRole('radio', { name: 'Another app' })).toBeChecked();
  await expect(page.getByRole('textbox', { name: 'Name' })).toBeFocused();
  await page.keyboard.type('Cửa hàng');
  await page.keyboard.press('Enter');

  await page.getByRole('button', { name: 'Choose the Postman files' }).click();
  await givePath(page, file);
  await page.getByRole('button', { name: 'Import 1 collection' }).click();
  await tree(page, /^Sách/).click();
  await tree(page, /Danh sách sách/).dblclick();
  await page.getByRole('button', { name: 'Send', exact: true }).click();
  await expect(page.getByText('200 OK')).toBeVisible();
});

test('importing an existing collection again: replace it, then undo', async ({
  openApp,
  bridge,
  server,
}) => {
  const file = join(bridge.folder, 'cua-hang.json');
  await writeFile(file, JSON.stringify(shopCollection(server.url)));
  const page = await openApp();
  await pick(page, file);
  await page.getByRole('button', { name: 'Import 1 collection' }).click();
  await expect(tree(page, /Cửa hàng 😀/)).toBeVisible();

  await writeFile(file, JSON.stringify(shopCollection(server.url, 'Cửa hàng mới')));
  await pick(page, file);
  await expect(page.getByText('“Cửa hàng 😀” is already in the workspace.')).toBeVisible();
  await page.getByRole('radio', { name: 'Replace the existing one' }).click();
  await page.getByRole('button', { name: 'Import 1 collection' }).click();
  await expect(tree(page, /Cửa hàng mới/)).toBeVisible();
  await expect(tree(page, /Cửa hàng 😀/)).toBeHidden();

  const toast = page.getByRole('dialog', { name: 'Imported “Cửa hàng mới”' });
  await toast.getByRole('button', { name: 'Undo' }).click();
  await expect(tree(page, /Cửa hàng 😀/)).toBeVisible();
  await expect(tree(page, /Cửa hàng mới/)).toBeHidden();
});

test('import a whole Postman ZIP backup from the settings page', async ({
  openApp,
  workspace,
  bridge,
  server,
}) => {
  const file = join(bridge.folder, 'postman-data.zip');
  await writeFile(
    file,
    zip({
      'archive.json': { collection: { a: true }, environment: { b: true } },
      'collection/a.json': shopCollection(server.url),
      'environment/b.json': localEnvironment({ price: '99000' }),
      'globals/globals.json': {
        ...localEnvironment({ chung: '1' }, 'Globals'),
        _postman_variable_scope: 'globals',
      },
    }),
  );
  const page = await openApp();
  await page.keyboard.press('Meta+,');
  await page.getByTestId('editor').getByRole('button', { name: 'Data', exact: true }).click();
  await page.getByRole('button', { name: 'Move…' }).click();
  await page.getByRole('button', { name: 'Choose the Postman files' }).click();
  await givePath(page, file);
  await page.getByRole('button', { name: 'Import 1 collection, 1 environment, 1 global' }).click();
  await expect(tree(page, /Cửa hàng 😀/)).toBeVisible();
  const { environments } = await workspace.call('workspace.tree');
  expect(environments).toHaveLength(1);
});

test('import a .env file, then update when the file changes', async ({
  openApp,
  workspace,
  bridge,
}) => {
  const file = join(bridge.folder, 'thu.env');
  await writeFile(file, 'HOST=http://a.vn\nAPI_KEY=khoa-dau\n');
  const page = await openApp();
  await pick(page, file);
  const table = page.getByRole('table', { name: 'Variables in the file' });
  await expect(table.getByRole('checkbox', { name: 'Keep API_KEY secret' })).toBeChecked();
  await expect(table.getByRole('checkbox', { name: 'Keep HOST secret' })).not.toBeChecked();
  await page.getByRole('checkbox', { name: 'Watch this file and tell me when it changes' }).click();
  await page.getByRole('button', { name: 'Import 1 environment' }).click();
  await expect(page.getByText(/^Watching /)).toBeVisible();

  await writeFile(file, 'HOST=http://b.vn\nAPI_KEY=khoa-sau\nMOI=1\n');
  await expect(page.getByText('The environment “thu” still has the old values.')).toBeVisible();
  await page.getByRole('contentinfo').getByRole('button', { name: 'thu.env has changed' }).click();
  // The corner message carries this name too, so pick the dialog with the list of differences.
  const difference = page
    .getByRole('dialog', { name: 'thu.env has changed' })
    .filter({ has: page.getByText('MOI') });
  await expect(difference.getByText('http://b.vn')).toBeVisible();
  await expect(difference.getByText('khoa-sau')).toBeHidden();
  await difference.getByRole('button', { name: 'Update' }).click();
  await expect(difference).toBeHidden();
  await expect(page.getByText('Updated 3 variables of “thu”')).toBeVisible();
  await expect(page.getByText(/^Watching /)).toBeVisible();

  const texts = await everyFile(workspace);
  expect(texts).toContain('API_KEY');
  for (const value of ['a.vn', 'b.vn', 'khoa-dau', 'khoa-sau']) expect(texts).not.toContain(value);
});

test('drop several files at once: broken ones name the line, the others still import', async ({
  openApp,
  server,
}) => {
  const page = await openApp();
  await dropFiles(page, {
    'hong.json': '{\n  "info": {"name": "Hỏng"},\n  "item": [,]\n}',
    'may-toi.json': JSON.stringify(localEnvironment({ host: server.url })),
    'cua-hang.json': JSON.stringify(shopCollection(server.url)),
  });
  const files = page.getByRole('listbox', { name: 'Files to import' });
  await files.getByRole('option', { name: /hong\.json/ }).click();
  await expect(page.getByText('On line 3, column 12')).toBeVisible();
  await page.getByRole('button', { name: 'Import 1 collection, 1 environment' }).click();
  await expect(tree(page, /Cửa hàng 😀/)).toBeVisible();
});

test('pasting content anywhere in the import box previews at once', async ({ openApp, server }) => {
  const page = await openApp();
  await page.keyboard.press('Meta+o');
  const input = page.getByRole('textbox', { name: /Or paste/ });
  await input.fill('{"info": ');
  await expect(page.getByText('On line 1, column 9')).toBeVisible();
  await input.fill(JSON.stringify(shopCollection(server.url)));
  await expect(page.getByRole('button', { name: 'Import 1 collection' })).toBeEnabled();
  await page.getByRole('button', { name: 'Back', exact: true }).click();
  await expect(input).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(page.getByRole('dialog')).toBeHidden();
});

test('importing into an existing collection makes it a folder there', async ({
  openApp,
  workspace,
  server,
}) => {
  const { collection } = await fillSample(workspace, server.url);
  const page = await openApp();
  await tree(page, /API cửa hàng/).click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Import here…' }).click();
  await expect(page.getByText('to import into “API cửa hàng”')).toBeVisible();
  await page
    .getByRole('textbox', { name: /Or paste/ })
    .fill(JSON.stringify(shopCollection(server.url)));
  await page.getByRole('button', { name: 'Import 1 collection' }).click();
  // Variable `host` already exists in the containing collection, so the old value is kept and the user told.
  await expect(page.getByText('already has this variable')).toBeVisible();
  await page.getByRole('button', { name: 'Done' }).click();
  const { nodes } = await workspace.call('workspace.tree');
  const children = nodes[collection]?.children.map((id) => nodes[id]);
  expect(children?.at(-1)).toMatchObject({ kind: 'folder', name: 'Cửa hàng 😀' });
});

test('choose a file and import by keyboard only', async ({
  openApp,
  bridge,
  server,
  workspace,
}) => {
  const folder = join(bridge.folder, 'du-lieu');
  await mkdir(folder);
  await writeFile(join(folder, 'a.json'), JSON.stringify(shopCollection(server.url)));
  await writeFile(join(folder, 'b.json'), JSON.stringify(localEnvironment({ host: 'a' })));
  const page = await openApp();
  await page.keyboard.press('Meta+o');
  await expect(page.getByRole('textbox', { name: /Or paste/ })).toBeFocused();
  await page.keyboard.type(folder);
  // A half-typed path reads nothing yet, since it could be a whole drive.
  await expect(page.getByRole('button', { name: 'Read', exact: true })).toBeVisible();
  await page.keyboard.press('Enter');
  const list = page.getByRole('listbox', { name: 'Files to import' });
  await expect(list).toBeVisible();
  await page.keyboard.press('Tab');
  while (!(await list.evaluate((element) => element === document.activeElement))) {
    await page.keyboard.press('Tab');
  }
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press(' ');
  await expect(
    page.getByRole('button', { name: 'Import 1 collection', exact: true }),
  ).toBeVisible();
  await page.keyboard.press('Enter');
  await expect(tree(page, 'Cửa hàng 😀')).toBeVisible();
  expect((await workspace.call('workspace.tree')).environments).toEqual([]);
});
