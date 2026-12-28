import { chmod, readdir, readFile, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import { blankCollection, blankFolder, blankRequest } from '../../src/state/blank';
import { expect, type TestWorkspace, test } from './app';

const tabs = (page: Page) => page.getByRole('tablist').first().getByRole('tab');
const address = (page: Page) =>
  page.getByRole('combobox', { name: 'URL' }).filter({ visible: true });

/** Ba request trong một collection, một cái nằm riêng trong folder. Mở mỗi cái một tab. */
async function openThree({ add, call }: TestWorkspace, openApp: () => Promise<Page>) {
  const settings = await call('settings.get', {});
  await call('settings.set', { settings: { ...settings, previewTabs: false } });
  const collection = await add({ kind: 'collection', ...blankCollection('Giỏ hàng') });
  const folder = await add({ kind: 'folder', ...blankFolder('Riêng') }, { parent: collection });
  const ids: string[] = [];
  for (const [name, parent] of [
    ['items', collection],
    ['coupons', collection],
    ['refund', folder],
  ] as const) {
    const doc = { kind: 'request' as const, ...blankRequest({ name, url: `/${name}` }) };
    ids.push(await add(doc, { parent }));
  }
  const page = await openApp();
  await page.getByRole('treeitem', { name: /Giỏ hàng/ }).click();
  await page.getByRole('treeitem', { name: /Riêng/ }).click();
  for (const name of ['items', 'coupons', 'refund']) {
    await page.getByRole('treeitem', { name: new RegExp(name) }).click();
  }
  await expect(tabs(page)).toHaveCount(3);
  return { page, ids };
}

/** Gõ thêm vào địa chỉ của request đang mở trong tab mang tên này. */
async function type(page: Page, name: string, text: string) {
  await tabs(page).filter({ hasText: name }).click();
  await address(page).click();
  await page.keyboard.press('Meta+ArrowRight');
  await page.keyboard.type(text);
  await expect(address(page)).toContainText(text);
}

const search = (page: Page) => page.getByRole('dialog', { name: 'Search tabs' });
const arrow = (page: Page) => page.getByRole('button', { name: 'Search tabs' }).first();

test('tích hai tab rồi bỏ, ⌘Z ở hàng tab trả lại đúng thứ tự và chữ đang gõ', async ({
  openApp,
  workspace,
}) => {
  const { page } = await openThree(workspace, openApp);
  await type(page, 'items', '?a=1');
  await type(page, 'refund', '?b=2');
  await expect(page.getByTitle('2 unsaved tabs')).toHaveText('2');

  await arrow(page).click();
  const card = search(page);
  await expect(card.getByRole('button', { name: 'Discard 0 tabs' })).toHaveAttribute(
    'aria-disabled',
    'true',
  );
  await card.getByRole('option', { name: /items/ }).click();
  // Đổi chữ tìm không làm mất dấu tích.
  await card.getByRole('combobox').fill('refund');
  await card.getByRole('option', { name: /refund/ }).click();
  await card.getByRole('combobox').fill('');
  await expect(card.getByRole('option', { name: /items/ })).toHaveAttribute('aria-checked', 'true');
  await card.getByRole('button', { name: 'Discard 2 tabs' }).click();

  await expect(tabs(page)).toHaveText([/coupons/]);
  await expect(page.getByText('Discarded 2 tabs')).toBeVisible();
  await tabs(page).first().focus();
  await page.keyboard.press('Meta+z');
  await expect(tabs(page)).toHaveText([/items/, /coupons/, /refund/]);
  await expect(page.getByTitle('2 unsaved tabs')).toHaveText('2');
  await tabs(page).filter({ hasText: 'items' }).click();
  await expect(address(page)).toContainText('/items?a=1');
});

test('lưu ba tab bằng bàn phím, một tab lỗi thì hai tab kia vẫn lưu', async ({
  openApp,
  workspace,
}) => {
  const { page, ids } = await openThree(workspace, openApp);
  for (const name of ['items', 'coupons', 'refund']) await type(page, name, `?${name}=1`);
  const locked = await folderWith(join(workspace.path, 'collections'), 'kind: folder');
  await chmod(locked, 0o555);
  try {
    await page.keyboard.press('Meta+Shift+a');
    const card = search(page);
    // Danh sách xếp tab vừa xem lên đầu; tích cả ba bằng mũi tên và phím cách.
    await page.keyboard.press('ArrowDown');
    await page.keyboard.press('ArrowUp');
    for (let at = 0; at < 3; at++) {
      await page.keyboard.press(' ');
      await page.keyboard.press('ArrowDown');
    }
    await card.getByRole('button', { name: 'Save 3 tabs' }).focus();
    await page.keyboard.press('Enter');
    await expect(page.getByText('Saved 2 tabs')).toBeVisible();
    await expect(tabs(page)).toHaveCount(3);
    await expect(page.getByTitle('1 unsaved tab')).toHaveText('1');
    const read = async (id: string) => (await workspace.call('item.read', { id })).doc;
    expect(await read(ids[0] ?? '')).toMatchObject({ params: [{ name: 'items', value: '1' }] });
    expect(await read(ids[2] ?? '')).toMatchObject({ params: [] });
  } finally {
    await chmod(locked, 0o755);
  }
});

test('request mới chưa có chỗ thì hỏi chỗ một lần cho cả nhóm', async ({ openApp }) => {
  const page = await openApp();
  for (const path of ['/mot', '/hai']) {
    await page.keyboard.press('Meta+t');
    await address(page).fill(`https://a.example${path}`);
  }
  await arrow(page).click();
  await search(page).getByRole('option', { name: /mot/ }).click();
  await search(page).getByRole('option', { name: /hai/ }).click();
  await search(page).getByRole('button', { name: 'Save 2 tabs' }).click();
  const ask = page.getByRole('dialog', { name: 'Where should the unsaved requests go?' });
  await ask.getByRole('button', { name: 'New collection' }).click();
  await page.keyboard.type('Nhận');
  await page.keyboard.press('Enter');
  await ask.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(page.getByText('Saved 2 tabs')).toBeVisible();
  await expect(page.getByTitle(/unsaved tabs?/)).toHaveCount(0);
});

test('file đổi trên đĩa trong lúc tab đã đóng thì hoàn tác không ghi đè bản mới', async ({
  openApp,
  workspace,
}) => {
  const { page, ids } = await openThree(workspace, openApp);
  // Cả hai bên cùng sửa đường dẫn, nên không ghép được.
  await type(page, 'items', '-cua-toi');
  await page.keyboard.press('Meta+w');
  await page.getByRole('dialog').getByRole('button', { name: "Don't save" }).click();
  await expect(tabs(page)).toHaveCount(2);

  const folder = await folderWith(join(workspace.path, 'collections'), 'kind: collection');
  const file = join(folder, (await readdir(folder)).find((name) => name.includes('items')) ?? '');
  const text = await readFile(file, 'utf8');
  await writeFile(file, text.replace('/items', '/items-tren-dia'));
  await expect
    .poll(async () => (await workspace.call('item.read', { id: ids[0] ?? '' })).doc)
    .toMatchObject({ url: '/items-tren-dia' });

  await page.getByRole('button', { name: 'Undo' }).click();
  await expect(tabs(page)).toHaveCount(3);
  await tabs(page).filter({ hasText: 'items' }).click();
  await expect(address(page)).toContainText('/items-cua-toi');
  await expect(page.getByRole('button', { name: 'Compare and choose' })).toBeVisible();
  expect(await readFile(file, 'utf8')).toContain('tren-dia');
});

/** Folder đầu tiên có file mô tả của nó chứa dòng này. */
async function folderWith(root: string, line: string): Promise<string> {
  const entries = await readdir(root, { withFileTypes: true, recursive: true });
  for (const entry of entries) {
    if (!entry.isFile()) continue;
    const text = await readFile(join(entry.parentPath, entry.name), 'utf8');
    if (text.includes(line)) return entry.parentPath;
  }
  throw new Error(`không thấy folder có ${line}`);
}

test('Delete trên một tab thì đóng tab đó, phím vẫn ở hàng tab', async ({ openApp, workspace }) => {
  const { page } = await openThree(workspace, openApp);
  await tabs(page).filter({ hasText: 'coupons' }).focus();
  await page.keyboard.press('Delete');
  await expect(tabs(page)).toHaveText([/items/, /refund/]);
  await expect(page.locator('[data-tabset-header] [role="tab"]:focus')).toHaveCount(1);
});
