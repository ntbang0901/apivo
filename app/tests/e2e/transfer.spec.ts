import { join } from 'node:path';
import { blankCollection } from '../../src/state/blank';
import { expect, test } from './app';
import type { Bridge } from './bridge';
import { fillSample } from './sample';

/** Workspace thứ hai trên cùng máy, có sẵn một collection trống. */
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

test('chọn ba request rồi chuyển sang workspace khác, chuyển nhầm thì hoàn tác được', async ({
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
  await page.getByRole('menuitem', { name: 'Chuyển tới…' }).click();

  const dialog = page.getByRole('dialog', { name: 'Chuyển 3 mục' });
  await expect(dialog.getByRole('searchbox', { name: 'Tìm collection hoặc folder' })).toBeFocused();
  await dialog.getByRole('combobox', { name: 'Workspace' }).click();
  await page.getByRole('option', { name: /Kho hàng/ }).click();
  await dialog.getByText('Nhận').click();
  // Hai môi trường có biến mà các request này dùng, nên được hỏi mang theo.
  await expect(dialog.getByRole('checkbox', { name: 'Production' })).toBeChecked();
  await dialog.getByRole('checkbox', { name: 'Production' }).click();
  await expect(dialog.getByText(/Giá trị bí mật ở lại máy này.*token \(Máy tôi\)/)).toBeVisible();
  await dialog.getByRole('button', { name: 'Chuyển', exact: true }).click();

  await expect(page.getByText('Đã chuyển 3 mục sang “Kho hàng”')).toBeVisible();
  await expect(row('Thêm sách')).toHaveCount(0);
  expect(await other.inside(other.collection)).toEqual(['Danh sách sách', 'Thêm sách', 'Đổi giá']);
  const there = await bridge.call('workspace.tree', {}, other.id);
  expect(there.environments.map((id) => there.nodes[id]?.name)).toEqual(['Máy tôi']);

  await page.getByRole('button', { name: 'Hoàn tác' }).click();
  await expect(row('Thêm sách')).toBeVisible();
  // Hoàn tác đưa về trước rồi mới bỏ ở nơi nhận, nên cây thấy lại chưa phải là đã xong.
  await expect.poll(() => other.inside(other.collection)).toEqual([]);
  const { nodes } = await workspace.call('workspace.tree', {});
  expect(nodes[books]?.children).toHaveLength(5);
});

test('cắt ở workspace này, dán ở workspace kia, rồi quay về bằng link', async ({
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
  await expect(page.getByRole('textbox', { name: 'Tên collection' })).toHaveValue('Nhận');
  await row('Nhận').click();
  await page.keyboard.press('Meta+v');
  await expect(row('Đăng nhập')).toBeVisible();
  const { nodes } = await workspace.call('workspace.tree', {});
  expect(nodes[login]).toBeUndefined();

  await palette(`s1post://open?workspace=${workspace.id}&item=${list}`);
  await expect(page.getByRole('textbox', { name: 'Tên request' })).toHaveValue('Danh sách sách');
  await expect(row('Danh sách sách')).toHaveAttribute('aria-selected', 'true');
});

test('request sang được workspace chưa có collection nào', async ({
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
  await page.getByRole('button', { name: 'Việc khác với request này' }).click();
  await page.getByRole('menuitem', { name: 'Chuyển tới…' }).click();
  const dialog = page.getByRole('dialog', { name: /“Đăng nhập”/ });
  await dialog.getByRole('radio', { name: 'Chép' }).click();
  await dialog.getByRole('combobox', { name: 'Workspace' }).click();
  await page.getByRole('option', { name: /Trống/ }).click();
  await dialog.getByRole('button', { name: 'Collection mới' }).click();
  await page.keyboard.type('Đồ chép về');
  await page.keyboard.press('Enter');
  await expect(dialog.getByRole('radio', { name: /Đồ chép về/ })).toBeChecked();
  await dialog.getByRole('button', { name: 'Chép', exact: true }).click();
  await expect(page.getByText('Đã chép “Đăng nhập” sang “Trống”')).toBeVisible();
  const { nodes } = await bridge.call('workspace.tree', {}, id);
  expect(Object.values(nodes).map((node) => node?.name)).toEqual(
    expect.arrayContaining(['Đồ chép về', 'Đăng nhập']),
  );
});
test('dán từ workspace khác thì được báo trước là chữ chưa lưu không đi theo', async ({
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
  await page.getByRole('combobox', { name: 'Địa chỉ' }).press('Meta+ArrowRight');
  await page.keyboard.type('/do-dang');
  await row('Đăng nhập').click();
  await page.keyboard.press('Meta+c');
  await page.keyboard.press('Meta+k');
  await page.keyboard.type(`s1post://open?workspace=${other.id}&item=${other.collection}`);
  await page.keyboard.press('Enter');
  await page.getByRole('button', { name: 'Chuyển sang', exact: true }).click();
  await row('Nhận').click();
  await page.keyboard.press('Meta+v');
  const dialog = page.getByRole('dialog', { name: 'Dán từ workspace khác' });
  await expect(dialog.getByText(/Còn chữ chưa lưu ở “Đăng nhập”/)).toBeVisible();
  await dialog.getByRole('button', { name: 'Dán', exact: true }).click();
  await expect(page.getByText('Đã chép “Đăng nhập” sang “Kho hàng”')).toBeVisible();
  expect(await other.inside(other.collection)).toEqual(['Đăng nhập']);
});

test('chuyển riêng một môi trường thì được hỏi mang theo môi trường gốc của nó', async ({
  openApp,
  workspace,
  server,
  bridge,
}) => {
  const { local, production } = await fillSample(workspace, server.url);
  const other = await second(bridge);
  const page = await openApp();
  await page.getByRole('navigation').getByRole('button', { name: 'Môi trường' }).click();
  const name = page.getByRole('button', { name: 'Production', exact: true }).first();
  await name.click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Chuyển tới…' }).click();
  const dialog = page.getByRole('dialog', { name: 'Chuyển “Production”' });
  await dialog.getByRole('combobox', { name: 'Workspace' }).click();
  await page.getByRole('option', { name: /Kho hàng/ }).click();
  await expect(dialog.getByRole('checkbox', { name: 'Máy tôi' })).toBeChecked();
  await dialog.getByRole('button', { name: 'Chuyển', exact: true }).click();
  await expect(page.getByText('Đã chuyển “Production” sang “Kho hàng”')).toBeVisible();
  await expect(name).toHaveCount(0);
  const { nodes } = await bridge.call('workspace.tree', {}, other.id);
  expect(nodes[local]?.name).toBe('Máy tôi');

  await page.getByRole('button', { name: 'Hoàn tác' }).click();
  await expect(name).toBeVisible();
  const { environments } = await workspace.call('workspace.tree', {});
  expect(environments).toEqual([local, production]);
  const there = await bridge.call('workspace.tree', {}, other.id);
  expect(there.environments).toEqual([]);
});
