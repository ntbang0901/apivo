import { readdir, readFile } from 'node:fs/promises';
import { join } from 'node:path';
import { blankCollection, blankField, blankRequest } from '../../src/state/blank';
import { expect, test } from './app';

test('create a collection from a template, fill the address and send at once', async ({
  openApp,
  workspace: _,
  server,
}) => {
  const page = await openApp();
  await page.getByRole('button', { name: 'Create from a template…' }).click();
  const dialog = page.getByRole('dialog', { name: 'Create a collection from a template' });
  await expect(dialog.getByRole('radio')).toHaveCount(8);
  await dialog.getByRole('radio', { name: /REST CRUD/ }).check();
  await dialog.getByRole('button', { name: 'POST Create' }).click();
  await expect(dialog.getByText('{{base}}/{{resource}}')).toBeVisible();
  await dialog.getByRole('textbox', { name: 'Collection name' }).fill('API sách');
  await dialog.getByRole('textbox', { name: /API address/ }).fill(server.url);
  await dialog.getByRole('textbox', { name: /Resource name in the path/ }).fill('books');
  await dialog.getByRole('button', { name: 'Create collection' }).click();

  await expect(page.getByRole('textbox', { name: 'Request name' })).toHaveValue('List');
  await expect(page.getByRole('treeitem', { name: 'API sách' })).toBeVisible();
  await page.keyboard.press('Meta+Enter');
  await expect(page.getByText('200 OK')).toBeVisible();
  expect(server.received.at(-1)).toMatchObject({ method: 'GET', path: '/books' });
});

test('saving a collection as a template leaves secret values out; then delete the template', async ({
  openApp,
  workspace,
  bridge,
}) => {
  const hidden = 'mot-hai-ba-bon-nam';
  const collection = await workspace.add({
    kind: 'collection',
    ...blankCollection('API kho'),
    headers: [blankField({ name: 'X-Api-Key', value: hidden })],
  });
  const place = { parent: collection };
  const url = 'http://localhost/kho';
  await workspace.add({ kind: 'request', ...blankRequest({ name: 'Tồn kho', url }) }, place);
  const page = await openApp();
  await page.getByRole('treeitem', { name: /API kho/ }).click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Save this collection as a template…' }).click();
  await page.getByRole('textbox', { name: 'Template name' }).fill('Kho của tôi');
  await page.keyboard.press('Enter');
  await expect(page.getByText(/Left blank what looked secret: .*X-Api-Key/)).toBeVisible();
  const folder = join(bridge.folder, 'data', 'templates');
  const [saved = ''] = await readdir(folder);
  const content = await readFile(join(folder, saved), 'utf8');
  expect(content).toContain('Tồn kho');
  expect(content).not.toContain(hidden);

  await page.getByRole('button', { name: 'View template' }).click();
  const dialog = page.getByRole('dialog', { name: 'Create a collection from a template' });
  await expect(dialog.getByRole('radio', { name: /Kho của tôi/ })).toBeChecked();
  await dialog.getByRole('button', { name: 'Delete the template “Kho của tôi”' }).click();
  await page.getByRole('button', { name: 'Delete template', exact: true }).click();
  await expect(dialog.getByRole('radio')).toHaveCount(8);
  expect(await readdir(folder)).toEqual([]);
});
