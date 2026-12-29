import { chmod, readdir, readFile, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import { blankCollection, blankFolder, blankRequest } from '../../src/state/blank';
import { expect, type TestWorkspace, test } from './app';

const tabs = (page: Page) => page.getByRole('tablist').first().getByRole('tab');
const address = (page: Page) =>
  page.getByRole('combobox', { name: 'URL' }).filter({ visible: true });

/** Three requests in a collection, one alone in a folder. Each opened in a tab. */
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

/** Types more into the address of the request open in the tab of this name. */
async function type(page: Page, name: string, text: string) {
  await tabs(page).filter({ hasText: name }).click();
  await address(page).click();
  await page.keyboard.press('Meta+ArrowRight');
  await page.keyboard.type(text);
  await expect(address(page)).toContainText(text);
}

const search = (page: Page) => page.getByRole('dialog', { name: 'Search tabs' });
const arrow = (page: Page) => page.getByRole('button', { name: 'Search tabs' }).first();

test('check two tabs and discard; ⌘Z on the tab row restores order and typed text', async ({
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
  // Changing the search text keeps the checks.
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

test('save three tabs by keyboard; one failing still saves the other two', async ({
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
    // The list puts the last viewed tab first; check all three with arrows and Space.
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

test('new requests with no place are asked for one once for the group', async ({ openApp }) => {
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

test('a file changed on disk after its tab closed: undo does not overwrite the new version', async ({
  openApp,
  workspace,
}) => {
  const { page, ids } = await openThree(workspace, openApp);
  // Both sides edit the path, so they cannot merge.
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

/** The first folder whose description file holds this line. */
async function folderWith(root: string, line: string): Promise<string> {
  const entries = await readdir(root, { withFileTypes: true, recursive: true });
  for (const entry of entries) {
    if (!entry.isFile()) continue;
    const text = await readFile(join(entry.parentPath, entry.name), 'utf8');
    if (text.includes(line)) return entry.parentPath;
  }
  throw new Error(`không thấy folder có ${line}`);
}

test('Delete on a tab closes it, keys staying on the tab row', async ({ openApp, workspace }) => {
  const { page } = await openThree(workspace, openApp);
  await tabs(page).filter({ hasText: 'coupons' }).focus();
  await page.keyboard.press('Delete');
  await expect(tabs(page)).toHaveText([/items/, /refund/]);
  await expect(page.locator('[data-tabset-header] [role="tab"]:focus')).toHaveCount(1);
});
