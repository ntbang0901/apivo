import { join } from 'node:path';
import { blankCollection } from '../../src/state/blank';
import { expect, test } from './app';
import { fillSample } from './sample';

test('delete a collection, find it in the trash, look inside and restore it in place', async ({
  openApp,
  workspace,
  server,
}) => {
  const { collection, list } = await fillSample(workspace, server.url);
  await workspace.add({ kind: 'collection', ...blankCollection('API kho') });
  const before = await workspace.call('workspace.tree', {});
  const page = await openApp();
  const row = (name: string | RegExp) => page.getByRole('treeitem', { name });
  await row(/API cửa hàng/).click();
  await page.keyboard.press('Meta+Backspace');
  await row(/API kho/).click();
  await page.keyboard.press('Meta+Backspace');
  await expect(page.getByText('No collections yet', { exact: true })).toBeVisible();

  await page.getByRole('button', { name: 'More actions for the tree' }).click();
  await page.getByRole('menuitem', { name: 'Trash' }).click();
  const bin = page.getByRole('listbox', { name: 'Trash' });
  await expect(bin.getByRole('option')).toHaveCount(2);
  await page.getByRole('searchbox', { name: 'Search by name' }).fill('cua hang');
  await expect(bin.getByRole('option')).toHaveCount(1);
  await expect(bin.getByRole('option')).toContainText('In 30 days');
  const preview = page.getByRole('region', { name: 'Preview' });
  await preview.getByRole('button', { name: 'Danh sách sách' }).click();
  await expect(preview.getByText('{{host}}/books')).toBeVisible();

  await preview.getByRole('button', { name: 'Restore', exact: true }).click();
  await expect(row(/API cửa hàng/)).toBeVisible();
  const { nodes } = await workspace.call('workspace.tree', {});
  expect(nodes[collection]?.children).toEqual(before.nodes[collection]?.children);
  expect(nodes[list]?.parent).toBe(before.nodes[list]?.parent);

  await page.getByRole('button', { name: 'Clear filter' }).click();
  await bin.getByRole('option', { name: /API kho/ }).click();
  await page.keyboard.press('Delete');
  await page.getByRole('button', { name: 'Delete forever', exact: true }).click();
  await expect(page.getByText('The trash is empty')).toBeVisible();
  expect(await workspace.call('trash.list', {})).toEqual([]);
});

test('with the old folder gone it asks for another place, even in another workspace', async ({
  openApp,
  workspace,
  server,
  bridge,
}) => {
  const { collection, books, list, create } = await fillSample(workspace, server.url);
  const path = join(bridge.folder, 'kho');
  const other = await bridge.call('workspace.create', { path, name: 'Kho hàng' });
  for (const id of [list, create, books]) await workspace.call('item.remove', { ids: [id] });
  const [folder] = await workspace.call('trash.list', {});
  await workspace.call('trash.purge', { ids: [folder?.id ?? ''] });

  const page = await openApp();
  await page.keyboard.press('Meta+k');
  await page.keyboard.type('open the trash');
  await page.keyboard.press('Enter');
  const bin = page.getByRole('listbox', { name: 'Trash' });
  await bin.getByRole('option', { name: /Danh sách sách/ }).click();
  await page.keyboard.press('Enter');
  const dialog = page.getByRole('dialog');
  await expect(dialog.getByText(/This item's old location is gone/)).toBeVisible();
  await dialog.getByText('API cửa hàng').click();
  await dialog.getByRole('button', { name: 'Restore' }).click();
  await expect(page.getByText('Restored “Danh sách sách”')).toBeVisible();
  const { nodes } = await workspace.call('workspace.tree', {});
  expect(nodes[list]?.parent).toBe(collection);

  await bin.getByRole('option', { name: /Thêm sách/ }).click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Restore elsewhere…' }).click();
  await dialog.getByRole('combobox', { name: 'Workspace' }).click();
  await page.getByRole('option', { name: /Kho hàng/ }).click();
  await dialog.getByRole('button', { name: 'New collection' }).click();
  await page.keyboard.type('Bring back');
  await page.keyboard.press('Enter');
  await dialog.getByRole('button', { name: 'Restore' }).click();
  await expect(page.getByText('Restored “Thêm sách” to “Kho hàng”')).toBeVisible();
  const there = await bridge.call('workspace.tree', {}, other.id);
  expect(Object.values(there.nodes).map((node) => node?.name)).toEqual(
    expect.arrayContaining(['Bring back', 'Thêm sách']),
  );
});
test('restore a deleted thing by keyboard only', async ({ openApp, workspace, server }) => {
  const { login, books } = await fillSample(workspace, server.url);
  await workspace.call('item.remove', { ids: [login] });
  await workspace.call('item.remove', { ids: [books] });
  const page = await openApp();
  await page.keyboard.press('Meta+k');
  await page.keyboard.type('open the trash');
  await page.keyboard.press('Enter');
  await expect(page.getByRole('listbox', { name: 'Trash' })).toBeFocused();
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('Shift+F10');
  // The menu shows before taking keys; pressing early sends arrows to the list behind.
  await expect(page.getByRole('menu')).toBeFocused();
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('Enter');
  await expect(page.getByText('Restored “Đăng nhập”')).toBeVisible();
  const { nodes } = await workspace.call('workspace.tree', {});
  expect(nodes[login]).toBeDefined();
  expect(nodes[books]).toBeUndefined();
});
