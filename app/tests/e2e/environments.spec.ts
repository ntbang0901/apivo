import { readdir, readFile } from 'node:fs/promises';
import { join } from 'node:path';
import { blankCollection, blankEnvironment, blankRequest } from '../../src/state/blank';
import { expect, openSection, test } from './app';
import { fillSample } from './sample';

test('secret variables work when sending but are in no workspace file', async ({
  openApp,
  workspace,
  server,
}) => {
  await fillSample(workspace, server.url);
  const page = await openApp();
  await openSection(page, 'Environments');
  await page.getByRole('button', { name: 'Use Máy tôi' }).click();
  await page.getByRole('button', { name: 'Máy tôi', exact: true }).first().dblclick();

  const table = page.getByRole('table', { name: 'Variables' });
  await table.getByRole('combobox', { name: 'Name, row 3' }).click();
  await page.keyboard.type('khoa');
  await table
    .getByRole('button', { name: 'Keep it secret, never written to a file' })
    .nth(1)
    .click();
  await table.getByRole('textbox', { name: 'Secret value, row 3' }).click();
  await page.keyboard.type('gia-tri-rieng');
  await page.keyboard.press('Meta+s');
  await expect(page.getByRole('button', { name: 'Save', exact: true })).toBeDisabled();

  await page.getByRole('treeitem', { name: /API cửa hàng/ }).click();
  await page.getByRole('treeitem', { name: /Đăng nhập/ }).dblclick();
  await page
    .getByRole('tab', { name: /^Headers/ })
    .first()
    .click();
  await page.getByRole('combobox', { name: 'Name, row 1' }).filter({ visible: true }).click();
  await page.keyboard.type('X-Khoa');
  await page.getByRole('combobox', { name: 'Value, row 1' }).filter({ visible: true }).click();
  await page.keyboard.type('{{khoa}}');
  await page.getByRole('button', { name: 'Send', exact: true }).click();
  await expect(page.getByText('200 OK')).toBeVisible();
  expect(server.received.at(-1)?.headers['x-khoa']).toBe('gia-tri-rieng');

  const files = (await readdir(workspace.path, { recursive: true })).filter((name) =>
    name.endsWith('.yaml'),
  );
  const texts = await Promise.all(
    files.map((name) => readFile(join(workspace.path, name), 'utf8')),
  );
  expect(texts.join('\n')).toContain('khoa');
  expect(texts.join('\n')).not.toContain('gia-tri-rieng');
});

test('moving to a collection with its own environment switches automatically, and can switch back', async ({
  openApp,
  workspace,
  server,
}) => {
  const { local, production } = await fillSample(workspace, server.url);
  await workspace.call('state.set', { key: 'environment', value: local });
  const other = await workspace.add({
    kind: 'collection',
    ...blankCollection('Kho vận 🚚'),
    environments: [production],
  });
  for (const name of ['Tạo vận đơn', 'Hủy vận đơn']) {
    await workspace.add(
      { kind: 'request', ...blankRequest({ name, url: server.url }) },
      { parent: other },
    );
  }
  const page = await openApp();
  const picker = page.getByRole('button', { name: /^Environment: / });
  await page.getByRole('treeitem', { name: /API cửa hàng/ }).click();
  await page.getByRole('treeitem', { name: /Đăng nhập/ }).dblclick();
  await expect(picker).toHaveText('Máy tôi');

  await page.getByRole('treeitem', { name: /Kho vận/ }).click();
  await page.getByRole('treeitem', { name: /Tạo vận đơn/ }).dblclick();
  await expect(page.getByText('Switched to environment Production')).toBeVisible();
  await expect(picker).toHaveText('Production');
  await page.getByRole('button', { name: 'Switch back' }).click();
  await expect(picker).toHaveText('Máy tôi');

  await page.getByRole('treeitem', { name: /Hủy vận đơn/ }).dblclick();
  await expect(page.getByRole('tab', { name: /Hủy vận đơn/ })).toBeVisible();
  await expect(picker).toHaveText('Máy tôi');
});

test('the environment picker: search, pin to the open collection, set default, see the override order', async ({
  openApp,
  workspace,
  server,
}) => {
  const { collection, production, local } = await fillSample(workspace, server.url);
  const page = await openApp();
  await page.getByRole('treeitem', { name: /API cửa hàng/ }).dblclick();
  await page.keyboard.press('Meta+e');
  const picker = page.getByRole('dialog', { name: 'Choose environment' });
  await expect(picker.getByRole('searchbox', { name: 'Find an environment' })).toBeFocused();
  await page.keyboard.type('prod');
  await expect(picker.getByRole('button', { name: 'Máy tôi', exact: true })).toBeHidden();
  await page.keyboard.press('Enter');
  await expect(picker).toBeHidden();
  await expect(page.getByRole('button', { name: 'Environment: Production' })).toBeVisible();

  const pin = async (name: string) => {
    await page.keyboard.press('Meta+e');
    await picker.getByRole('button', { name: `More actions for ${name}` }).click();
    await page.getByRole('menuitem', { name: 'Pin to API cửa hàng' }).click();
  };
  await pin('Production');
  await expect(picker.getByRole('region', { name: 'Pinned to API cửa hàng' })).toBeVisible();
  await expect(picker.getByText('Production › Máy tôi › API cửa hàng › Globals')).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(picker).toBeHidden();
  await pin('Máy tôi');
  await page.keyboard.press('Escape');
  const pinned = page.getByRole('list', { name: 'Recommended environments' });
  await pinned.getByRole('button', { name: 'Make Máy tôi the default' }).click();
  const read = async () => (await workspace.call('item.read', { id: collection })).doc;
  await expect.poll(read).toMatchObject({ environments: [local, production] });
});

test('comparing environments: see missing variables, fill them in the table, secrets stay out of files', async ({
  openApp,
  workspace,
  server,
}) => {
  const { local } = await fillSample(workspace, server.url);
  const staging = await workspace.add({
    kind: 'environment',
    ...blankEnvironment('Staging'),
  });
  const page = await openApp();
  await page.keyboard.press('Meta+e');
  await page.getByRole('button', { name: 'Compare environments' }).click();
  await page.getByRole('checkbox', { name: 'Missing only (2)' }).click();
  await page.getByRole('textbox', { name: 'price in Staging' }).fill('120000');
  await page.getByRole('textbox', { name: 'token in Staging' }).fill('bi-mat-2');
  await page.keyboard.press('Enter');
  await expect(page.getByText('No variables match.')).toBeVisible();
  const read = async (id: string) => (await workspace.call('item.read', { id })).doc;
  await expect
    .poll(() => read(staging))
    .toMatchObject({
      variables: [
        { name: 'price', value: '120000', secret: false },
        { name: 'token', value: null, secret: true },
      ],
    });
  expect(await workspace.call('variables.reveal', { scope: staging, name: 'token' })).toBe(
    'bi-mat-2',
  );
  await page.getByRole('checkbox', { name: 'Missing only' }).click();
  await page.getByRole('textbox', { name: 'price in Máy tôi' }).fill('1');
  await page.keyboard.press('Tab');
  await expect.poll(() => read(local)).toMatchObject({ variables: [{ value: '1' }, {}] });
});
