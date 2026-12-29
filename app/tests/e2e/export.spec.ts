import { readFile } from 'node:fs/promises';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import type { ExampleDoc } from '../../src/engine/api';
import { blankBody, blankCollection, blankFolder, blankRequest } from '../../src/state/blank';
import { expect, openSection, type TestWorkspace, test } from './app';
import type { Bridge } from './bridge';

const SECRET = 'khoa-that-cua-cua-hang';

async function fillShop({ add, call }: TestWorkspace, server: string): Promise<string> {
  const collection = await add({
    kind: 'collection',
    ...blankCollection('Cửa hàng 😀'),
    variables: [
      { name: 'host', value: server, description: '', secret: false, enabled: true },
      { name: 'khoa', value: null, description: '', secret: true, enabled: true },
    ],
  });
  const folder = await add({ kind: 'folder', ...blankFolder('Đơn') }, { parent: collection });
  await add(
    {
      kind: 'request',
      ...blankRequest({
        name: 'Xem đơn',
        url: '{{host}}/echo',
        headers: [{ name: 'X-Khoa', value: '{{khoa}}', description: '', enabled: true }],
        scripts: {
          beforeRequest: '',
          afterResponse: "pm.test('Trả về 200', () => pm.response.to.have.status(200));",
        },
      }),
    },
    { parent: folder },
  );
  await call('variables.set', { scope: collection, name: 'khoa', value: SECRET, secret: true });
  return collection;
}

const tree = (page: Page, name: string | RegExp) => page.getByRole('treeitem', { name });

/** Answers the path dialog, which replaces the save file dialog when the app runs in a browser. */
async function givePath(page: Page, path: string): Promise<void> {
  const field = page.getByRole('textbox', { name: 'Full path' });
  await field.fill(path);
  await field.press('Enter');
}

async function exportFromTree(page: Page, name: RegExp): Promise<void> {
  await tree(page, name).first().click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Export…' }).click();
}

const target = (bridge: Bridge, name: string) => join(bridge.folder, name);

async function importFile(page: Page, path: string): Promise<void> {
  await page.keyboard.press('Meta+o');
  await page.getByRole('button', { name: 'Choose files', exact: true }).click();
  await givePath(page, path);
}

test('export a collection in two clicks without secrets, import it as a copy and send', async ({
  openApp,
  workspace,
  bridge,
  server,
}) => {
  await fillShop(workspace, server.url);
  const page = await openApp();
  await exportFromTree(page, /Cửa hàng/);

  const dialog = page.getByRole('dialog', { name: 'Export “Cửa hàng 😀”' });
  await expect(dialog.getByText('1 secret value is left out of the file: khoa.')).toBeVisible();
  await expect(dialog.getByText('Cửa hàng 😀.postman_collection.json')).toBeVisible();
  const file = target(bridge, 'cua-hang.json');
  await dialog.getByRole('button', { name: 'Export', exact: true }).click();
  await givePath(page, file);
  await expect(page.getByText('Exported')).toBeVisible();
  await expect(dialog).toBeHidden();
  const written = await readFile(file, 'utf8');
  expect(written).toContain('{{host}}/echo');
  expect(written).not.toContain(SECRET);

  await importFile(page, file);
  await page.getByRole('radio', { name: 'Make a copy', exact: true }).check();
  await page.getByRole('button', { name: 'Import 1 collection' }).click();
  await expect(tree(page, /Cửa hàng/)).toHaveCount(2);
  // Opens only the copy, so the sent request is surely from the import.
  await tree(page, /Cửa hàng 😀 \(/).press('ArrowRight');
  await tree(page, /^Đơn/).press('ArrowRight');
  await tree(page, /Xem đơn/).dblclick();
  await page.getByRole('button', { name: 'Send', exact: true }).click();
  await expect(page.getByText('200 OK')).toBeVisible();
  expect(server.received.at(-1)?.path).toBe('/echo');
});

test('turning on writing secret values changes the button and the file holds values', async ({
  openApp,
  workspace,
  bridge,
  server,
}) => {
  await fillShop(workspace, server.url);
  const page = await openApp();
  await exportFromTree(page, /Cửa hàng/);
  const dialog = page.getByRole('dialog', { name: 'Export “Cửa hàng 😀”' });
  await dialog.getByRole('checkbox', { name: 'Include secret values' }).check();
  await expect(dialog.getByText('Anyone with the file can use them.')).toBeVisible();
  await dialog.getByRole('button', { name: 'Export with secrets' }).click();
  const file = target(bridge, 'co-bi-mat.json');
  await givePath(page, file);
  await expect(page.getByText('Exported')).toBeVisible();
  expect(await readFile(file, 'utf8')).toContain(SECRET);
});

test('export everything from Settings then import into a new workspace with the same item count', async ({
  openApp,
  workspace,
  bridge,
  server,
}) => {
  await fillShop(workspace, server.url);
  await workspace.add({
    kind: 'environment',
    name: 'Try',
    description: '',
    color: '',
    careful: false,
    confirmChanges: false,
    extends: null,
    variables: [{ name: 'a', value: '1', description: '', secret: false, enabled: true }],
  });
  const page = await openApp();
  await page.keyboard.press('Meta+Comma');
  await page.getByTestId('editor').getByRole('button', { name: 'Data', exact: true }).click();

  for (const [button, name] of [
    ['Back up…', 'sao-luu.zip'],
    ['Export…', 'dump.zip'],
  ] as const) {
    await page.getByRole('button', { name: button, exact: true }).click();
    const dialog = page.getByRole('dialog', { name: 'Export all data' });
    await dialog.getByRole('button', { name: 'Export', exact: true }).click();
    await givePath(page, target(bridge, name));
    await expect(dialog).toBeHidden();
    await expectSameCounts(bridge, target(bridge, name), name);
  }
});

test('export .http files, import them back and send', async ({
  openApp,
  workspace,
  bridge,
  server,
}) => {
  const formats = await workspace.call('import.formats');
  test.skip(!formats.some(({ id }) => id === 'http-file'), 'the app cannot read .http files yet');
  await fillShop(workspace, server.url);
  const page = await openApp();
  await exportFromTree(page, /Cửa hàng/);
  const dialog = page.getByRole('dialog', { name: 'Export “Cửa hàng 😀”' });
  await dialog.getByRole('combobox', { name: 'Format' }).click();
  await page.getByRole('option', { name: '.http file' }).click();
  await dialog.getByRole('radio', { name: 'Files in a folder' }).click();
  const folder = target(bridge, 'http');
  await dialog.getByRole('button', { name: 'Export', exact: true }).click();
  await givePath(page, folder);
  await expect(dialog).toBeHidden();

  await importFile(page, join(folder, 'Cửa hàng 😀.http'));
  await page.getByRole('button', { name: /^Import 1 collection/ }).click();
  await tree(page, /^Cửa hàng 😀$/)
    .last()
    .press('ArrowRight');
  await tree(page, /Xem đơn/)
    .last()
    .dblclick();
  await page.getByRole('button', { name: 'Send', exact: true }).click();
  await expect(page.getByText('200 OK')).toBeVisible();
  expect(server.received.at(-1)?.path).toBe('/echo');
});

test('changing format changes the file list, and a text file can be copied', async ({
  openApp,
  workspace,
  server,
}) => {
  await fillShop(workspace, server.url);
  const page = await openApp();
  await exportFromTree(page, /Cửa hàng/);
  const dialog = page.getByRole('dialog', { name: 'Export “Cửa hàng 😀”' });
  await expect(dialog.getByRole('button', { name: 'Copy' })).toBeVisible();
  await dialog.getByRole('combobox', { name: 'Format' }).click();
  await page.getByRole('option', { name: '.http file' }).click();
  await expect(dialog.getByText('Cửa hàng 😀.http')).toBeVisible();
  await expect(dialog.getByText('http-client.private.env.json')).toBeVisible();
  await expect(dialog.getByRole('button', { name: 'Copy' })).toBeHidden();
});

test('exporting without touching the mouse', async ({ openApp, workspace, bridge, server }) => {
  await fillShop(workspace, server.url);
  const page = await openApp();
  await tree(page, /Cửa hàng/).dblclick();
  await page.keyboard.press('ControlOrMeta+Shift+P');
  await page.getByRole('dialog', { name: 'Quick search' }).getByRole('combobox').fill('> Export…');
  await page.keyboard.press('Enter');
  const dialog = page.getByRole('dialog', { name: 'Export “Cửa hàng 😀”' });
  await expect(dialog.getByRole('button', { name: 'Export', exact: true })).toBeFocused();
  await page.keyboard.press('Enter');
  const file = target(bridge, 'ban-phim.json');
  await givePath(page, file);
  await expect(dialog).toBeHidden();
  expect(await readFile(file, 'utf8')).toContain('{{host}}/echo');
});

test('a literal password in an example leads to exactly that example', async ({
  openApp,
  workspace,
}) => {
  const collection = await workspace.add({ kind: 'collection', ...blankCollection('Kho') });
  const header = {
    name: 'X-Api-Key',
    value: 'mat-khau-trong-vi-du',
    description: '',
    enabled: true,
  };
  const example: ExampleDoc = {
    id: 'vd',
    name: 'Khi có khóa',
    baseline: false,
    rules: { ignored: [], anyOrder: false, key: '', keyOrder: false },
    request: {
      method: 'GET',
      url: 'http://a.test',
      params: [],
      pathParams: [],
      headers: [header],
      body: blankBody(),
    },
    response: {
      status: 200,
      reason: '',
      headers: [],
      body: '',
      base64: false,
      cut: false,
      language: 'json',
    },
  };
  await workspace.add(
    { kind: 'request', ...blankRequest({ name: 'Xem kho', examples: [example] }) },
    { parent: collection },
  );
  const page = await openApp();
  await exportFromTree(page, /^Kho/);
  const plain = page.getByRole('region', { name: 'Secrets typed in plain text' });
  await expect(plain.getByRole('listitem')).toHaveCount(1);
  await plain.getByRole('button', { name: 'Go there' }).click();
  await expect(page.getByRole('tab', { name: /Khi có khóa/, selected: true })).toBeVisible();
});

test('select several collections and export once, one file each', async ({
  openApp,
  workspace,
  server,
}) => {
  await fillShop(workspace, server.url);
  await workspace.add({ kind: 'collection', ...blankCollection('Kho') });
  const page = await openApp();
  await tree(page, /^Kho/).click();
  await tree(page, /Cửa hàng/).click({ modifiers: ['Meta'] });
  await exportFromTree(page, /Cửa hàng/);
  const dialog = page.getByRole('dialog', { name: 'Export 2 items' });
  await expect(dialog.getByText('Kho.postman_collection.json')).toBeVisible();
  await expect(dialog.getByText('Cửa hàng 😀.postman_collection.json')).toBeVisible();
});

test('export one environment from its menu, secret values staying on the machine', async ({
  openApp,
  workspace,
  bridge,
}) => {
  const environment = await workspace.add({
    kind: 'environment',
    name: 'Máy thật',
    description: '',
    color: '',
    careful: false,
    confirmChanges: false,
    extends: null,
    variables: [
      { name: 'host', value: 'http://a.vn', description: '', secret: false, enabled: true },
      { name: 'khoa', value: null, description: '', secret: true, enabled: true },
    ],
  });
  await workspace.call('variables.set', {
    scope: environment,
    name: 'khoa',
    value: SECRET,
    secret: true,
  });
  const page = await openApp();
  await openSection(page, 'Environments');
  await page.getByRole('button', { name: 'Máy thật', exact: true }).first().click({
    button: 'right',
  });
  await page.getByRole('menuitem', { name: 'Export…' }).click();
  const dialog = page.getByRole('dialog', { name: 'Export “Máy thật”' });
  await expect(dialog.getByText('Máy thật.postman_environment.json')).toBeVisible();
  const file = target(bridge, 'moi-truong.json');
  await dialog.getByRole('button', { name: 'Export', exact: true }).click();
  await givePath(page, file);
  await expect(dialog).toBeHidden();
  const written = JSON.parse(await readFile(file, 'utf8'));
  expect(written.values).toEqual([
    expect.objectContaining({ key: 'host', value: 'http://a.vn' }),
    expect.objectContaining({ key: 'khoa', value: '', type: 'secret' }),
  ]);
});

test('export global variables from the menu then drag the file into another workspace to import', async ({
  openApp,
  workspace,
  bridge,
}) => {
  const { doc } = await workspace.call('item.read', { id: 'globals' });
  if (doc.kind !== 'environment') throw new Error('global variables must be an environment');
  const variables = [
    { name: 'vung', value: 'miền bắc 😀', description: '', secret: false, enabled: true },
    { name: 'khoa', value: null, description: '', secret: true, enabled: true },
  ];
  await workspace.call('item.save', { id: 'globals', doc: { ...doc, variables } });
  await workspace.call('variables.set', {
    scope: 'globals',
    name: 'khoa',
    value: SECRET,
    secret: true,
  });
  const page = await openApp();
  await openSection(page, 'Environments');
  await page.getByRole('button', { name: 'Globals', exact: true }).first().click({
    button: 'right',
  });
  await page.getByRole('menuitem', { name: 'Export…' }).click();
  const dialog = page.getByRole('dialog', { name: 'Export “Globals”' });
  await expect(dialog.getByText('Cửa hàng sách.postman_globals.json')).toBeVisible();
  const file = target(bridge, 'toan-cuc.json');
  await dialog.getByRole('button', { name: 'Export', exact: true }).click();
  await givePath(page, file);
  await expect(dialog).toBeHidden();
  const written = await readFile(file, 'utf8');
  expect(written).not.toContain(SECRET);

  const path = join(bridge.folder, 'noi-khac');
  const { id } = await bridge.call('workspace.create', { path, name: 'Nơi khác' });
  // The path opening a new window for a workspace, as when opening another window.
  await page.goto('about:blank');
  await page.goto(`${bridge.url}&workspace=${encodeURIComponent(path)}`);
  await expect(page.getByRole('button', { name: /Nơi khác/ }).first()).toBeVisible();
  await dropFile(page, 'toan-cuc.postman_globals.json', written);
  await page.getByRole('button', { name: /^Import/ }).click();
  await expect
    .poll(async () => JSON.stringify(await bridge.call('item.read', { id: 'globals' }, id)))
    .toContain('miền bắc 😀');
});

async function dropFile(page: Page, name: string, content: string): Promise<void> {
  const data = await page.evaluateHandle(
    (file) => {
      const transfer = new DataTransfer();
      transfer.items.add(new File([file.content], file.name));
      return transfer;
    },
    { name, content },
  );
  const place = page.locator('[role="tabpanel"], [role="tablist"]').first();
  await place.dispatchEvent('dragover', { dataTransfer: data });
  await expect(page.getByText('Drop to import')).toBeVisible();
  await place.dispatchEvent('drop', { dataTransfer: data });
}

/** Imports files into an empty workspace then compares item counts with the original. */
async function expectSameCounts(bridge: Bridge, path: string, name: string): Promise<void> {
  const { id } = await bridge.call('workspace.create', {
    path: join(bridge.folder, `moi-${name}`),
    name,
  });
  const plan = await bridge.call(
    'import.read',
    { id: name, sources: [{ type: 'path', path }] },
    id,
  );
  const choices = plan.files.map((file) => ({
    file: file.id,
    collections: file.collections.map(() => 'add' as const),
    environments: file.environments.map(() => 'add' as const),
    requests: false,
    globals: 'missing' as const,
  }));
  await bridge.call('import.apply', { id: name, choices }, id);
  const tree = await bridge.call('workspace.tree', {}, id);
  const kinds = Object.values(tree.nodes).map((node) => node?.kind);
  const count = (kind: string) => kinds.filter((one) => one === kind).length;
  expect([
    count('collection'),
    count('folder'),
    count('request'),
    tree.environments.length,
  ]).toEqual([1, 1, 1, 1]);
}
