import { readdir, readFile } from 'node:fs/promises';
import { join } from 'node:path';
import { expect, test } from './app';

test('first run: create a workspace and a collection, still there after reopening', async ({
  bridge,
  page,
}) => {
  await page.goto(bridge.url);
  await page.getByRole('button', { name: /Create workspace/ }).click();
  const dialog = page.getByRole('dialog');
  await dialog.getByRole('textbox', { name: 'Name' }).fill('Dự án mới');
  const folder = join(bridge.folder, 'du-an-moi');
  await dialog.getByRole('textbox', { name: 'Folder' }).fill(folder);
  await dialog.getByRole('button', { name: 'Create', exact: true }).click();

  await page.getByRole('button', { name: 'Create collection' }).click();
  await expect(page.getByRole('textbox', { name: 'New name' })).toBeFocused();
  await page.keyboard.type('Orders');
  await page.keyboard.press('Enter');
  await expect(page.getByRole('treeitem', { name: 'Orders' })).toBeVisible();

  const files = (await readdir(folder, { recursive: true })).filter((name) =>
    name.endsWith('.yaml'),
  );
  const texts = await Promise.all(files.map((name) => readFile(join(folder, name), 'utf8')));
  expect(texts.join('\n')).toContain('Orders');

  await page.goto(bridge.url);
  await expect(page.getByRole('treeitem', { name: 'Orders' })).toBeVisible();
  await expect(page.getByText('Dự án mới').first()).toBeVisible();
});
