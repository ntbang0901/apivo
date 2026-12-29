import { readFile, writeFile } from 'node:fs/promises';
import { dirname, join } from 'node:path';
import type { Page } from '@playwright/test';
import { blankCollection } from '../../src/state/blank';
import { socket } from '../kinds';
import { expect, type TestWorkspace, test } from './app';
import { fillSample } from './sample';

const NAME = 'Giá trực tiếp 📈';

/** A WebSocket file beside the sample collection's requests. */
async function fill(workspace: TestWorkspace, server: string) {
  const sample = await fillSample(workspace, server);
  const doc = socket({
    name: NAME,
    url: '{{host}}/gia',
    message: { type: 'json', text: '{ "may": "{{host}}" }' },
  });
  const id = await workspace.add(doc, { parent: sample.collection });
  const { path } = await workspace.call('item.read', { id });
  return { ...sample, id, path };
}

const row = (page: Page, name: string | RegExp) => page.getByRole('treeitem', { name });
const parentOf = async (workspace: TestWorkspace, id: string) =>
  (await workspace.call('workspace.tree', {})).nodes[id]?.parent;

test('a WebSocket file opens, drags, duplicates, deletes and restores like an item', async ({
  openApp,
  workspace,
  server,
}) => {
  const { id, books, collection } = await fill(workspace, server.url);
  const page = await openApp();
  await row(page, /API cửa hàng/).click();
  await row(page, NAME).click();
  await expect(page.getByRole('combobox', { name: 'URL' })).toContainText('/gia');
  await expect(page.getByRole('button', { name: 'Connect', exact: true })).toBeVisible();

  await row(page, NAME).dragTo(page.getByRole('treeitem', { name: /^Sách/ }));
  await expect.poll(() => parentOf(workspace, id)).toBe(books);
  await row(page, NAME).click();
  await page.keyboard.press('Meta+d');
  await expect(row(page, new RegExp(NAME))).toHaveCount(2);
  await page.keyboard.press('Meta+Backspace');
  await expect(row(page, new RegExp(NAME))).toHaveCount(1);

  await page.getByRole('button', { name: 'More actions for the tree' }).click();
  await page.getByRole('menuitem', { name: 'Trash' }).click();
  await page.getByRole('listbox', { name: 'Trash' }).getByRole('option').click();
  const preview = page.getByRole('region', { name: 'Preview' });
  await preview.getByRole('button', { name: 'Restore', exact: true }).click();
  await expect(row(page, new RegExp(NAME))).toHaveCount(2);
  const { nodes } = await workspace.call('workspace.tree', {});
  expect(nodes[books]?.children.map((child) => nodes[child]?.kind)).toContain('websocket');
  expect(nodes[collection]?.children).not.toContain(id);
});

test('find and replace, variable rename and outside edits all reach the WebSocket file, unknown kinds left alone', async ({
  openApp,
  workspace,
  server,
}) => {
  const { id, path } = await fill(workspace, server.url);
  const stranger = join(dirname(path), 'la.yaml');
  const written = 'kind: la\nname: Loại lạ\nurl: "{{host}}/gia"\n';
  await writeFile(stranger, written);
  const page = await openApp();
  await row(page, /API cửa hàng/).click();

  // A file of a kind the app does not know is still reported broken, and not overwritten.
  await row(page, /Broken file/).click();
  await expect(page.getByRole('tabpanel').filter({ visible: true })).toContainText(
    'This app version cannot open the kind "la"',
  );

  await page.keyboard.press('Meta+Shift+F');
  await page.keyboard.type('/gia');
  await page.getByRole('button', { name: 'Show the replace field' }).click();
  await page.getByRole('textbox', { name: 'Replace with' }).fill('/bang-gia');
  await page.getByRole('button', { name: /^Replace \d+/ }).click();
  await expect.poll(() => readFile(path, 'utf8')).toContain('{{host}}/bang-gia');

  const uses = await workspace.call('workspace.tree', {});
  const collection = uses.nodes[id]?.parent ?? '';
  await workspace.call('variables.rename', {
    scope: collection,
    name: 'host',
    to: 'may',
    others: [],
    drafts: [],
  });
  await expect.poll(() => readFile(path, 'utf8')).toContain('{{may}}/bang-gia');
  expect((await workspace.call('item.read', { id })).doc).toMatchObject({
    message: { text: '{ "may": "{{may}}" }' },
  });

  await page.getByRole('button', { name: 'Items', exact: true }).click();
  await row(page, NAME).click();
  const address = page.getByRole('combobox', { name: 'URL' }).filter({ visible: true });
  await expect(address).toContainText('{{may}}/bang-gia');
  // A message half typed while the file is edited outside: both changes must survive.
  await page.getByRole('textbox', { name: 'Message content' }).fill('đang gõ dở');
  const text = await readFile(path, 'utf8');
  await writeFile(path, text.replace('/bang-gia', '/sua-ngoai-app'));
  await expect(address).toContainText('{{may}}/sua-ngoai-app');
  await expect(page.getByRole('textbox', { name: 'Message content' })).toContainText('đang gõ dở');
  expect(await readFile(stranger, 'utf8')).toBe(written);
});

test('switch to another workspace, then import back from that very file', async ({
  openApp,
  workspace,
  server,
  bridge,
}) => {
  const { id, path } = await fill(workspace, server.url);
  const file = join(bridge.folder, 'gia.yaml');
  await writeFile(file, await readFile(path, 'utf8'));
  const other = await bridge.call('workspace.create', {
    path: join(bridge.folder, 'kho'),
    name: 'Kho hàng',
  });
  const doc = { kind: 'collection' as const, ...blankCollection('Nhận') };
  await bridge.call('item.create', { doc, place: {} }, other.id);
  const page = await openApp();
  await row(page, /API cửa hàng/).click();
  await row(page, NAME).click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Move to…' }).click();
  const dialog = page.getByRole('dialog');
  await dialog.getByRole('combobox', { name: 'Workspace' }).click();
  await page.getByRole('option', { name: /Kho hàng/ }).click();
  await dialog.getByText('Nhận').click();
  await dialog.getByRole('button', { name: 'Move', exact: true }).click();
  await expect(row(page, NAME)).toHaveCount(0);
  const there = await bridge.call('workspace.tree', {}, other.id);
  expect(Object.values(there.nodes).find((node) => node?.name === NAME)?.kind).toBe('websocket');
  await expect.poll(() => parentOf(workspace, id)).toBeUndefined();

  await page.keyboard.press('Meta+o');
  await page.getByRole('button', { name: 'Choose files', exact: true }).click();
  await page.getByRole('textbox', { name: 'Full path' }).fill(file);
  await page.keyboard.press('Enter');
  const preview = page.getByRole('dialog', { name: 'Preview import' });
  await preview.getByRole('button', { name: /^Import 1 / }).click();
  await expect
    .poll(async () => {
      const { nodes } = await workspace.call('workspace.tree', {});
      return Object.values(nodes).filter((node) => node?.kind === 'websocket').length;
    })
    .toBe(1);
});

test('an old HTTP request opened and saved again leaves the file byte for byte', async ({
  openApp,
  workspace,
  server,
}) => {
  const { login } = await fillSample(workspace, server.url);
  const { path } = await workspace.call('item.read', { id: login });
  const before = await readFile(path, 'utf8');
  const page = await openApp();
  await row(page, /API cửa hàng/).click();
  await row(page, /Đăng nhập/).click();
  const address = page.getByRole('combobox', { name: 'URL' }).filter({ visible: true });
  await address.click();
  await page.keyboard.press('Meta+ArrowRight');
  await page.keyboard.type('x');
  await page.keyboard.press('Meta+s');
  await expect.poll(() => readFile(path, 'utf8')).not.toBe(before);
  await page.keyboard.press('Backspace');
  await page.keyboard.press('Meta+s');
  await expect.poll(() => readFile(path, 'utf8')).toBe(before);
});
