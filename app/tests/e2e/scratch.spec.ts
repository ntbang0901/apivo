import { mkdir, readdir, readFile, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import { expect, test } from './app';

const quick = (page: Page) => page.getByRole('textbox', { name: 'Paste a URL or a cURL command' });
const switcher = (page: Page) => page.getByRole('button', { name: /^Switch workspace, / });
const tree = (page: Page) => page.getByRole('tree', { name: 'Collections' });
const STRIP = 'This is the scratch space. It only lives on this machine.';

test('a new machine: try sending at once, then create a workspace carrying everything done', async ({
  bridge,
  page,
  server,
}) => {
  await page.goto(bridge.url);
  await expect(quick(page)).toBeFocused();
  await quick(page).fill(`${server.url}/books`);
  await page.keyboard.press('Enter');
  await expect.poll(() => server.received.at(-1)?.path).toBe('/books');
  await expect(page.getByText('200 OK').filter({ visible: true })).toBeVisible();
  await expect(switcher(page)).toHaveAccessibleName('Switch workspace, Scratch space is open');

  await page.keyboard.press('Meta+s');
  const save = page.getByRole('dialog', { name: 'Save request' });
  await save.getByRole('textbox', { name: 'Name', exact: true }).fill('Danh sách sách');
  await save.getByRole('button', { name: 'New collection' }).click();
  await save.getByRole('textbox', { name: 'New collection name' }).fill('Try');
  await page.keyboard.press('Enter');
  await save.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(save).toBeHidden();

  const scratch = await bridge.call('workspace.scratch');
  const environment = { kind: 'environment', name: 'Máy mình', variables: [] };
  await bridge.call('item.create', { doc: environment as never, place: {} }, scratch.id);

  const send = page.getByRole('button', { name: 'Send', exact: true });
  for (const count of [2, 3]) {
    await send.click();
    await expect.poll(() => server.received.length).toBe(count);
  }
  await page.keyboard.press('Meta+t');
  await page.keyboard.type(`${server.url}/chua-luu`);

  await switcher(page).click();
  await expect(page.getByText(STRIP).filter({ visible: true })).toBeVisible();
  await page.getByRole('button', { name: 'Create a workspace from this…' }).click();
  const dialog = page.getByRole('dialog', { name: 'Create workspace' });
  const carry = dialog.getByRole('checkbox', {
    name: 'Bring the scratch space along: 2 requests, 1 environment, 3 sends',
  });
  await expect(carry).toBeChecked();
  await dialog.getByRole('textbox', { name: 'Name' }).fill('Dự án mới');
  const folder = join(bridge.folder, 'du-an-moi');
  await dialog.getByRole('textbox', { name: 'Folder' }).fill(folder);
  await dialog.getByRole('button', { name: 'Create', exact: true }).click();

  await expect(switcher(page)).toHaveAccessibleName('Switch workspace, Dự án mới is open');
  await expect(tree(page).getByRole('treeitem', { name: 'Try' })).toBeVisible();
  await expect(page.getByRole('tab', { name: /chua-luu/ })).toBeVisible();
  await expect(page.getByRole('tab', { name: /Danh sách sách/ })).toBeVisible();
  const made = await bridge.call('workspace.open', { path: folder });
  expect(await bridge.call('history.list', {}, made.id)).toHaveLength(3);
  const names = await readdir(folder, { recursive: true });
  const texts = await Promise.all(
    names
      .filter((name) => name.endsWith('.yaml'))
      .map((name) => readFile(join(folder, name), 'utf8')),
  );
  expect(texts.join('\n')).toContain('Danh sách sách');
  expect(texts.join('\n')).toContain('Máy mình');

  const again = await bridge.call('workspace.scratch');
  expect(again.id).not.toBe(made.id);
  const empty = await bridge.call('workspace.tree', {}, again.id);
  expect([...empty.collections, ...empty.environments]).toEqual([]);
});

test('pasting curl on the welcome screen sends right; a broken command is reported in place', async ({
  bridge,
  page,
  server,
}) => {
  await page.goto(bridge.url);
  await quick(page).fill('curl -X');
  await page.getByRole('button', { name: 'Send it' }).click();
  await expect(page.getByRole('alert')).toBeVisible();
  await expect(quick(page)).toHaveValue('curl -X');
  await expect(switcher(page)).toBeHidden();

  const command = `curl -X POST '${server.url}/echo' \\\n  -H 'X-Thu: mot' \\\n  -d '{"a":1}'`;
  await quick(page).fill(command);
  await quick(page).press('Enter');
  await expect.poll(() => server.received.length).toBe(1);
  expect(server.received[0]?.method).toBe('POST');
  expect(server.received[0]?.headers['x-thu']).toBe('mot');
  expect(server.received[0]?.body).toBe('{"a":1}');
  await expect(switcher(page)).toHaveAccessibleName('Switch workspace, Scratch space is open');
});

test('with work left in the scratch area the welcome screen offers the way back', async ({
  bridge,
  page,
}) => {
  await page.goto(bridge.url);
  await expect(quick(page)).toBeFocused();
  const back = page.getByRole('button', { name: /^Scratch space/ });
  await expect(back).toBeHidden();

  const scratch = await bridge.call('workspace.scratch');
  const doc = { kind: 'collection', name: 'Thử nhanh' };
  await bridge.call('item.create', { doc: doc as never, place: {} }, scratch.id);
  await page.reload();
  await expect(back).toContainText('1 collection');
  await back.click();
  await expect(tree(page).getByRole('treeitem', { name: 'Thử nhanh' })).toBeVisible();
});

test('move the scratch area into an existing workspace, then undo', async ({
  bridge,
  openApp,
  workspace,
}) => {
  const global = async (id: string, variables: unknown[]) => {
    const { doc } = await bridge.call('item.read', { id: 'globals' }, id);
    await bridge.call('item.save', { id: 'globals', doc: { ...doc, variables } as never }, id);
  };
  await global(workspace.id, [{ name: 'chung', value: 'của sách' }]);
  const scratch = await bridge.call('workspace.scratch');
  const doc = { kind: 'collection', name: 'Thử nhanh' };
  await bridge.call('item.create', { doc: doc as never, place: {} }, scratch.id);
  await global(scratch.id, [{ name: 'chung', value: 'của nháp' }]);

  const page = await openApp();
  await switcher(page).click();
  await page.getByRole('button', { name: /^Scratch space/ }).click();
  await expect(tree(page).getByRole('treeitem', { name: 'Thử nhanh' })).toBeVisible();
  await page.getByRole('button', { name: 'Move into an existing workspace…' }).first().click();
  const dialog = page.getByRole('dialog', {
    name: 'Move the scratch space into an existing workspace',
  });
  const collections = dialog.getByRole('checkbox', { name: 'Collections (1)' });
  const move = dialog.getByRole('button', { name: 'Move', exact: true });
  await expect(collections).toBeChecked();
  const environments = dialog.getByRole('checkbox', { name: 'Environments (0)' });
  await expect(environments).toBeDisabled();
  await expect(environments).not.toBeChecked();
  await collections.uncheck();
  await expect(move).toBeDisabled();
  await collections.check();
  await move.click();

  await expect(switcher(page)).toHaveAccessibleName('Switch workspace, Cửa hàng sách is open');
  await expect(tree(page).getByRole('treeitem', { name: 'Thử nhanh' })).toBeVisible();
  await expect(page.getByText(/“Cửa hàng sách” keeps its own value for: chung/)).toBeVisible();
  await page.getByRole('button', { name: 'Undo' }).click();

  await expect(switcher(page)).toHaveAccessibleName('Switch workspace, Scratch space is open');
  await expect(tree(page).getByRole('treeitem', { name: 'Thử nhanh' })).toBeVisible();
  const books = await bridge.call('workspace.tree', {}, workspace.id);
  expect(books.collections).toEqual([]);
});

test('an empty box opens the scratch area at the address bar; the scratch area cannot use Git and can be exported', async ({
  bridge,
  page,
}) => {
  await page.goto(bridge.url);
  await expect(quick(page)).toBeFocused();
  await page.getByRole('button', { name: 'Send it' }).click();
  await expect(page.getByRole('combobox', { name: 'URL' })).toBeFocused();

  const scratch = await bridge.call('workspace.scratch');
  const doc = { kind: 'collection', name: 'Thử nhanh' };
  await bridge.call('item.create', { doc: doc as never, place: {} }, scratch.id);
  await page.getByRole('button', { name: 'Git', exact: true }).click();
  await expect(
    page.getByText("The scratch space can't do this.").filter({ visible: true }),
  ).toBeVisible();

  await switcher(page).click();
  await page.getByRole('button', { name: 'Export to a file…' }).last().click();
  const dialog = page.getByRole('dialog', { name: /^Export/ });
  await dialog.getByRole('button', { name: 'Export', exact: true }).click();
  const target = join(bridge.folder, 'khu-nhap.zip');
  const field = page.getByRole('textbox', { name: 'Full path' });
  await field.fill(target);
  await field.press('Enter');
  await expect.poll(async () => (await readFile(target).catch(() => '')).length).toBeGreaterThan(0);
});

test('creating a workspace in a folder with files already carries tabs and unsaved text along', async ({
  bridge,
  page,
  server,
}) => {
  await page.goto(bridge.url);
  await quick(page).fill(`${server.url}/books`);
  await quick(page).press('Enter');
  await expect.poll(() => server.received.length).toBe(1);
  const folder = join(bridge.folder, 'repo');
  await mkdir(folder);
  await writeFile(join(folder, 'README.md'), 'mã nguồn');

  await page.keyboard.press('Meta+w');
  await page.getByRole('tree', { name: 'Collections' }).getByText('/books').click();
  await switcher(page).click();
  await page.getByRole('button', { name: 'Create a workspace from this…' }).last().click();
  const dialog = page.getByRole('dialog', { name: 'Create workspace' });
  await dialog.getByRole('textbox', { name: 'Name' }).fill('Trong repo');
  await dialog.getByRole('textbox', { name: 'Folder' }).fill(folder);
  await expect(
    dialog.getByRole('checkbox', { name: /^Bring the scratch space along/ }),
  ).toBeChecked();
  await dialog.getByRole('button', { name: 'Create', exact: true }).click();

  await expect(switcher(page)).toHaveAccessibleName('Switch workspace, Trong repo is open');
  await expect(page.getByRole('tab', { name: /books/ })).toBeVisible();
  await expect(page.getByRole('combobox', { name: 'URL' })).toHaveValue(`${server.url}/books`);
  const made = await bridge.call('workspace.open', { path: folder });
  expect(await bridge.call('history.list', {}, made.id)).toHaveLength(1);
  expect(await readFile(join(folder, 'README.md'), 'utf8')).toBe('mã nguồn');
});

test('a dataset in the scratch area moves into an existing workspace with its data file and half-written SQL, then undo', async ({
  bridge,
  openApp,
  workspace,
}) => {
  const scratch = await bridge.call('workspace.scratch');
  const { id } = await bridge.call('dataset.sample', {}, scratch.id);
  const page = await openApp();
  await switcher(page).click();
  await page.getByRole('button', { name: /^Scratch space/ }).click();
  await expect(switcher(page)).toHaveAccessibleName('Switch workspace, Scratch space is open');
  await page.getByRole('button', { name: 'Data', exact: true }).first().click();
  await page.getByRole('button', { name: 'Sample customers', exact: true }).first().click();
  await page
    .getByRole('button', { name: 'New SQL query', exact: true })
    .filter({ visible: true })
    .click();
  const sql = page.getByRole('textbox', { name: 'SQL query' }).filter({ visible: true });
  await sql.fill('SELECT count(*) AS tong FROM customers');

  await switcher(page).click();
  await expect(page.getByText(STRIP).filter({ visible: true }).last()).toBeVisible();
  await page.getByRole('button', { name: 'Move into an existing workspace…' }).last().click();
  const dialog = page.getByRole('dialog', {
    name: 'Move the scratch space into an existing workspace',
  });
  await expect(dialog.getByRole('checkbox', { name: 'Datasets (1)' })).toBeChecked();
  await dialog.getByRole('button', { name: 'Move', exact: true }).click();

  await expect(switcher(page)).toHaveAccessibleName('Switch workspace, Cửa hàng sách is open');
  await expect(sql).toContainText('SELECT count(*) AS tong FROM customers');
  await page.getByRole('button', { name: 'Run', exact: true }).filter({ visible: true }).click();
  await expect(page.getByRole('grid').filter({ visible: true })).toContainText('100');
  const files = join(workspace.path, 'datasets/files');
  expect(await readdir(files)).toHaveLength(1);

  await page.getByRole('button', { name: 'Undo' }).click();
  await expect(switcher(page)).toHaveAccessibleName('Switch workspace, Scratch space is open');
  await expect(sql).toContainText('SELECT count(*) AS tong FROM customers');
  const back = await bridge.call('dataset.shape', { id }, scratch.id);
  expect(back.sources[0]).toMatchObject({ status: 'ready', rows: 100 });
  expect(await readdir(files)).toEqual([]);
});
