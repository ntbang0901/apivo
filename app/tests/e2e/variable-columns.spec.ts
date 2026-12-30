import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { expect, test } from './app';

/** All text in the workspace files. */
const filesOf = (folder: string) =>
  readdirSync(folder, { recursive: true, withFileTypes: true })
    .filter((entry) => entry.isFile())
    .map((entry) => readFileSync(join(entry.parentPath, entry.name), 'utf8'))
    .join('\n');

test('a Current value still being stored is sent, not the one before it', async ({
  openApp,
  workspace,
  server,
}) => {
  const collection = await workspace.add({
    kind: 'collection',
    name: 'Shop',
    variables: [{ name: 'port', value: '80' }],
  } as never);
  await workspace.add(
    {
      kind: 'request',
      name: 'Books',
      method: 'GET',
      url: `${server.url}/books?p={{port}}`,
    } as never,
    { parent: collection } as never,
  );
  const page = await openApp();
  // A slow disk: the value is still on its way when Send is pressed.
  await page.route('**/rpc', async (route) => {
    if (route.request().postDataJSON().method === 'variables.set') {
      await new Promise((done) => setTimeout(done, 1500));
    }
    await route.continue();
  });
  const tree = page.getByRole('tree', { name: 'Collections' });
  await tree.getByRole('treeitem', { name: 'Shop', exact: true }).dblclick();
  await page.getByRole('tab', { name: /^Variables/ }).click();
  await page.getByRole('button', { name: 'Initial and Current columns' }).click();
  await page.getByRole('combobox', { name: 'Current, row 1' }).fill('81');
  await tree.getByRole('treeitem', { name: 'Shop', exact: true }).click();
  await tree.getByRole('treeitem', { name: /Books/ }).click();
  await page.getByRole('button', { name: 'Send', exact: true }).click();
  await expect.poll(() => server.received.at(-1)?.path).toBe('/books?p=81');
});

test('Current values are sent while the file keeps Initial until Persist all', async ({
  openApp,
  workspace,
  server,
}) => {
  const collection = await workspace.add({
    kind: 'collection',
    name: 'Cửa hàng',
    variables: [
      { name: 'goc', value: 'chung' },
      { name: 'cong', value: '80' },
      { name: 'khoa', secret: true },
    ],
  } as never);
  await workspace.add(
    {
      kind: 'request',
      name: 'Xem sách',
      method: 'GET',
      url: `${server.url}/books?g={{goc}}&c={{cong}}`,
    } as never,
    { parent: collection } as never,
  );
  const page = await openApp();
  const tree = page.getByRole('tree', { name: 'Collections' });
  const variables = async () => {
    await tree.getByRole('treeitem', { name: 'Cửa hàng', exact: true }).dblclick();
    await page.getByRole('tab', { name: /^Variables/ }).click();
  };
  const current = (row: number) => page.getByRole('combobox', { name: `Current, row ${row}` });

  await variables();
  await page.getByRole('button', { name: 'Initial and Current columns' }).click();
  await current(1).fill('rieng');
  await current(2).fill('81');
  await page.getByLabel('Secret value, row 3').fill('rat-kin');
  await current(1).click();

  // A double click opening the tab folds the tree, so click once more to open.
  await tree.getByRole('treeitem', { name: 'Cửa hàng', exact: true }).click();
  await tree.getByRole('treeitem', { name: /Xem sách/ }).click();
  await page.getByRole('button', { name: 'Send', exact: true }).click();
  await expect.poll(() => server.received.at(-1)?.path).toBe('/books?g=rieng&c=81');
  expect(filesOf(workspace.path)).toContain('chung');
  expect(filesOf(workspace.path)).not.toContain('rieng');

  await variables();
  await page.getByRole('button', { name: 'Persist all' }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Write to file' }).click();
  await expect(page.getByText('Wrote 2 values into Initial')).toBeVisible();
  expect(filesOf(workspace.path)).toContain('rieng');
  expect(filesOf(workspace.path)).not.toContain('rat-kin');

  await page.getByRole('button', { name: 'Undo' }).click();
  await expect.poll(() => filesOf(workspace.path)).not.toContain('rieng');
  await expect(current(1)).toHaveValue('rieng');

  await page.getByRole('button', { name: 'Reset all' }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Clear', exact: true }).click();
  await expect(current(1)).toHaveValue('');
  await expect(current(1)).toHaveAttribute('placeholder', 'chung');
  await page.getByRole('button', { name: 'Undo' }).click();
  await expect(current(2)).toHaveValue('81');
});
