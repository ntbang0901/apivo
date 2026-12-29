import { join } from 'node:path';
import { blankCollection } from '../../src/state/blank';
import { expect, openSection, test } from './app';
import type { Bridge } from './bridge';
import { fillSample } from './sample';

/** A second workspace on the same machine, with an empty collection. */
async function second(bridge: Bridge) {
  const path = join(bridge.folder, 'kho');
  const { id } = await bridge.call('workspace.create', { path, name: 'Kho hàng' });
  const doc = { kind: 'collection' as const, ...blankCollection('Nhận') };
  const made = await bridge.call('item.create', { doc, place: {} }, id);
  const inside = async (parent: string) => {
    const { nodes } = await bridge.call('workspace.tree', {}, id);
    return (nodes[parent]?.children ?? []).map((child) => nodes[child]?.name);
  };
  return { id, path, collection: made.id, inside };
}

test('select three requests and move to another workspace, undoing if moved by mistake', async ({
  openApp,
  workspace,
  server,
  bridge,
}) => {
  const { books } = await fillSample(workspace, server.url);
  const other = await second(bridge);
  const page = await openApp();
  const row = (name: string | RegExp) => page.getByRole('treeitem', { name });
  await row(/API cửa hàng/).click();
  await row('Sách').click();
  await row('Danh sách sách').click();
  await row('Thêm sách').click({ modifiers: ['Meta'] });
  await row('Đổi giá').click({ modifiers: ['Meta'] });
  await row('Đổi giá').click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Move to…' }).click();

  const dialog = page.getByRole('dialog', { name: 'Move 3 items' });
  await expect(
    dialog.getByRole('searchbox', { name: 'Find a collection or folder' }),
  ).toBeFocused();
  await dialog.getByRole('combobox', { name: 'Workspace' }).click();
  await page.getByRole('option', { name: /Kho hàng/ }).click();
  await dialog.getByText('Nhận').click();
  // Two environments hold variables these requests use, so it asks to bring them.
  await expect(dialog.getByRole('checkbox', { name: 'Production' })).toBeChecked();
  await dialog.getByRole('checkbox', { name: 'Production' }).click();
  await expect(dialog.getByText(/Secret values are not copied.*token \(Máy tôi\)/)).toBeVisible();
  await dialog.getByRole('button', { name: 'Move', exact: true }).click();

  await expect(page.getByText('Moved 3 items to “Kho hàng”')).toBeVisible();
  await expect(row('Thêm sách')).toHaveCount(0);
  expect(await other.inside(other.collection)).toEqual(['Danh sách sách', 'Thêm sách', 'Đổi giá']);
  const there = await bridge.call('workspace.tree', {}, other.id);
  expect(there.environments.map((id) => there.nodes[id]?.name)).toEqual(['Máy tôi']);

  await page.getByRole('button', { name: 'Undo' }).click();
  await expect(row('Thêm sách')).toBeVisible();
  // Undo brings them back before removing from the destination, so seeing them again is not done yet.
  await expect.poll(() => other.inside(other.collection)).toEqual([]);
  const { nodes } = await workspace.call('workspace.tree', {});
  expect(nodes[books]?.children).toHaveLength(5);
});

test('cut in this workspace, paste in the other, then return by link', async ({
  openApp,
  workspace,
  server,
  bridge,
}) => {
  const { login, list } = await fillSample(workspace, server.url);
  const other = await second(bridge);
  const page = await openApp();
  const row = (name: string | RegExp) => page.getByRole('treeitem', { name });
  const palette = async (text: string) => {
    await page.keyboard.press('Meta+k');
    await page.keyboard.type(text);
    await page.keyboard.press('Enter');
  };
  await row(/API cửa hàng/).click();
  await row('Đăng nhập').click();
  await page.keyboard.press('Meta+x');
  await palette(`s1post://open?workspace=${other.id}&item=${other.collection}`);
  await expect(page.getByRole('textbox', { name: 'Collection name' })).toHaveValue('Nhận');
  await row('Nhận').click();
  await page.keyboard.press('Meta+v');
  await expect(row('Đăng nhập')).toBeVisible();
  const { nodes } = await workspace.call('workspace.tree', {});
  expect(nodes[login]).toBeUndefined();

  await palette(`s1post://open?workspace=${workspace.id}&item=${list}`);
  await expect(page.getByRole('textbox', { name: 'Request name' })).toHaveValue('Danh sách sách');
  await expect(row('Danh sách sách')).toHaveAttribute('aria-selected', 'true');
});

test('a request can move into a workspace with no collection', async ({
  openApp,
  workspace,
  server,
  bridge,
}) => {
  await fillSample(workspace, server.url);
  const path = join(bridge.folder, 'trong');
  const { id } = await bridge.call('workspace.create', { path, name: 'Trống' });
  const page = await openApp();
  await page.getByRole('treeitem', { name: /API cửa hàng/ }).click();
  await page.getByRole('treeitem', { name: 'Đăng nhập' }).dblclick();
  await page.getByRole('button', { name: 'More actions for this request' }).click();
  await page.getByRole('menuitem', { name: 'Move to…' }).click();
  const dialog = page.getByRole('dialog', { name: /“Đăng nhập”/ });
  await dialog.getByRole('radio', { name: 'Copy' }).click();
  await dialog.getByRole('combobox', { name: 'Workspace' }).click();
  await page.getByRole('option', { name: /Trống/ }).click();
  await dialog.getByRole('button', { name: 'New collection' }).click();
  await page.keyboard.type('Đồ chép về');
  await page.keyboard.press('Enter');
  await expect(dialog.getByRole('navigation').locator('[aria-current]')).toContainText(
    'Đồ chép về',
  );
  await dialog.getByRole('button', { name: 'Copy', exact: true }).click();
  await expect(page.getByText('Copied “Đăng nhập” to “Trống”')).toBeVisible();
  const { nodes } = await bridge.call('workspace.tree', {}, id);
  expect(Object.values(nodes).map((node) => node?.name)).toEqual(
    expect.arrayContaining(['Đồ chép về', 'Đăng nhập']),
  );
});
test('pasting from another workspace warns first that unsaved text does not come along', async ({
  openApp,
  workspace,
  server,
  bridge,
}) => {
  await fillSample(workspace, server.url);
  const other = await second(bridge);
  const page = await openApp();
  const row = (name: string | RegExp) => page.getByRole('treeitem', { name });
  await row(/API cửa hàng/).click();
  await row('Đăng nhập').dblclick();
  await page.getByRole('combobox', { name: 'URL' }).press('Meta+ArrowRight');
  await page.keyboard.type('/do-dang');
  await row('Đăng nhập').click();
  await page.keyboard.press('Meta+c');
  await page.keyboard.press('Meta+k');
  await page.keyboard.type(`s1post://open?workspace=${other.id}&item=${other.collection}`);
  await page.keyboard.press('Enter');
  await page.getByRole('button', { name: 'Switch to it', exact: true }).click();
  await row('Nhận').click();
  await page.keyboard.press('Meta+v');
  const dialog = page.getByRole('dialog', { name: 'Paste from another workspace' });
  await expect(
    dialog.getByText(/still has unsaved changes|unsaved changes in “Đăng nhập”/),
  ).toBeVisible();
  await dialog.getByRole('button', { name: 'Paste', exact: true }).click();
  await expect(page.getByText('Copied “Đăng nhập” to “Kho hàng”')).toBeVisible();
  expect(await other.inside(other.collection)).toEqual(['Đăng nhập']);
});

test('moving one environment asks to bring its base environment', async ({
  openApp,
  workspace,
  server,
  bridge,
}) => {
  const { local, production } = await fillSample(workspace, server.url);
  const other = await second(bridge);
  const page = await openApp();
  await openSection(page, 'Environments');
  const name = page.getByRole('button', { name: 'Production', exact: true }).first();
  await name.click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Move to…' }).click();
  const dialog = page.getByRole('dialog', { name: 'Move “Production”' });
  await dialog.getByRole('combobox', { name: 'Workspace' }).click();
  await page.getByRole('option', { name: /Kho hàng/ }).click();
  await expect(dialog.getByRole('checkbox', { name: 'Máy tôi' })).toBeChecked();
  await dialog.getByRole('button', { name: 'Move', exact: true }).click();
  await expect(page.getByText('Moved “Production” to “Kho hàng”')).toBeVisible();
  await expect(name).toHaveCount(0);
  const { nodes } = await bridge.call('workspace.tree', {}, other.id);
  expect(nodes[local]?.name).toBe('Máy tôi');

  await page.getByRole('button', { name: 'Undo' }).click();
  await expect(name).toBeVisible();
  const { environments } = await workspace.call('workspace.tree', {});
  expect(environments).toEqual([local, production]);
  const there = await bridge.call('workspace.tree', {}, other.id);
  expect(there.environments).toEqual([]);
});
