import type { Page } from '@playwright/test';
import { blankCollection, blankFolder, blankRequest } from '../../src/state/blank';
import { expect, test } from './app';

const open = async (page: Page) => {
  await page.keyboard.press('Meta+t');
  await page.getByRole('combobox', { name: 'URL' }).fill('https://a.example/books');
  await page.keyboard.press('Meta+s');
  const dialog = page.getByRole('dialog', { name: 'Save request' });
  await expect(dialog.getByRole('textbox', { name: 'Name', exact: true })).toBeFocused();
  return dialog;
};

test('go into folders to choose where to save, back out by the path, and write a description at once', async ({
  openApp,
  workspace,
}) => {
  const shop = await workspace.add({ kind: 'collection', ...blankCollection('Cửa hàng') });
  const orders = await workspace.add(
    { kind: 'folder', ...blankFolder('Đơn hàng') },
    { parent: shop },
  );
  await workspace.add(
    { kind: 'request', ...blankRequest({ name: 'Đặt đơn' }) },
    { parent: orders },
  );
  await workspace.add({ kind: 'folder', ...blankFolder('Kho') }, { parent: shop });
  const page = await openApp();
  const dialog = await open(page);
  const save = dialog.getByRole('button', { name: 'Save', exact: true });
  const path = dialog.getByRole('navigation', { name: 'Save to' });
  await expect(path).toContainText('Select a collection or folder');
  await expect(save).toBeDisabled();
  await expect(dialog.getByRole('button', { name: 'New collection' })).toBeVisible();

  const height = (await dialog.boundingBox())?.height;
  await dialog.getByRole('button', { name: 'Cửa hàng' }).click();
  await expect(save).toBeEnabled();
  await dialog.getByRole('button', { name: 'Đơn hàng' }).click();
  await expect(path.locator('[aria-current]')).toHaveText('Đơn hàng');
  // Requests are there to show what is inside, not a place to save.
  await expect(dialog.getByText('Đặt đơn')).toBeVisible();
  await expect(dialog.getByRole('button', { name: 'Đặt đơn' })).toHaveCount(0);
  expect((await dialog.boundingBox())?.height).toBe(height);

  await path.getByRole('button', { name: 'Cửa hàng' }).click();
  await dialog.getByRole('button', { name: 'New folder' }).click();
  await page.keyboard.type('Báo cáo');
  await page.keyboard.press('Enter');
  await expect(path.locator('[aria-current]')).toHaveText('Báo cáo');

  await dialog.getByRole('button', { name: 'Add description' }).click();
  await page.keyboard.type('Danh sách **sách**');
  await save.click();
  await expect(dialog).toHaveCount(0);
  const { nodes } = await workspace.call('workspace.tree');
  const all = Object.values(nodes).flatMap((node) => node ?? []);
  const saved = all.find(({ name, kind }) => kind === 'request' && name !== 'Đặt đơn');
  expect(nodes[saved?.parent ?? '']?.name).toBe('Báo cáo');
  const { doc } = await workspace.call('item.read', { id: saved?.id ?? '' });
  expect(doc).toMatchObject({ description: 'Danh sách **sách**' });
});

test('choose where to save by keyboard only, finding deep folders', async ({
  openApp,
  workspace,
}) => {
  const shop = await workspace.add({ kind: 'collection', ...blankCollection('Cửa hàng') });
  const orders = await workspace.add(
    { kind: 'folder', ...blankFolder('Đơn hàng') },
    { parent: shop },
  );
  await workspace.add({ kind: 'folder', ...blankFolder('Đơn cũ') }, { parent: orders });
  await workspace.add({ kind: 'collection', ...blankCollection('Nhân sự') });
  const page = await openApp();
  const dialog = await open(page);
  const current = dialog.getByRole('navigation', { name: 'Save to' }).locator('[aria-current]');
  const search = dialog.getByRole('searchbox', { name: 'Find a collection or folder' });
  await search.fill('đơn cũ');
  await expect(dialog.getByRole('button', { name: 'Đơn cũ Cửa hàng / Đơn hàng' })).toBeVisible();
  await page.keyboard.press('Enter');
  await expect(current).toHaveText('Đơn cũ');
  await expect(search).toHaveValue('');
  await expect(dialog).toBeVisible();

  await dialog.getByRole('navigation').getByRole('button', { name: 'Collection' }).click();
  await search.focus();
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('ArrowDown');
  await expect(dialog.getByRole('button', { name: 'Nhân sự' })).toBeFocused();
  await page.keyboard.press('ArrowUp');
  await page.keyboard.press('ArrowRight');
  await expect(current).toHaveText('Cửa hàng');
  await expect(dialog.getByRole('button', { name: 'Đơn hàng' })).toBeFocused();
  await page.keyboard.press('ArrowLeft');
  await expect(current).toHaveCount(0);
});

test('with no collection yet, create one in the dialog', async ({ openApp }) => {
  const page = await openApp();
  const dialog = await open(page);
  await dialog.getByRole('button', { name: 'Create collection' }).click();
  await page.keyboard.type('Kho sách');
  await page.keyboard.press('Escape');
  await expect(dialog.getByRole('button', { name: 'Create collection' })).toBeVisible();
  await dialog.getByRole('button', { name: 'Create collection' }).click();
  await page.keyboard.type('Kho sách');
  await page.keyboard.press('Enter');
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(page.getByRole('treeitem', { name: /Kho sách/ })).toBeVisible();
});
