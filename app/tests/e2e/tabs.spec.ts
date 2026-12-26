import type { Page } from '@playwright/test';
import { blankCollection, blankFolder, blankRequest } from '../../src/state/blank';
import { expect, type TestWorkspace, test } from './app';
import { fillSample } from './sample';

test('bấm một lần mở tab tạm, sửa rồi thì tab được giữ, đóng thì hỏi lưu', async ({
  openApp,
  workspace,
  server,
}) => {
  await fillSample(workspace, server.url);
  const page = await openApp();
  const tabs = page.getByRole('tablist').first();
  await page.getByRole('treeitem', { name: /API cửa hàng/ }).click();
  await page.getByRole('treeitem', { name: 'Sách' }).click();
  await page.getByRole('treeitem', { name: /Thêm sách/ }).click();
  await page.getByRole('treeitem', { name: /Danh sách sách/ }).click();
  await expect(tabs.getByRole('tab')).toHaveText([/Danh sách sách/]);

  await page.getByRole('combobox', { name: 'Địa chỉ' }).click();
  await page.keyboard.press('Meta+ArrowRight');
  await page.keyboard.type('&sort=price');
  await page.getByRole('treeitem', { name: /Thêm sách/ }).click();
  await expect(tabs.getByRole('tab')).toHaveText([/Danh sách sách/, /Thêm sách/]);

  await tabs.getByRole('tab', { name: /Danh sách sách/ }).click();
  await page.keyboard.press('Meta+w');
  const dialog = page.getByRole('dialog');
  await expect(dialog).toContainText('Danh sách sách');
  await dialog.getByRole('button', { name: 'Lưu', exact: true }).click();
  await expect(tabs.getByRole('tab')).toHaveText([/Thêm sách/]);

  await page.keyboard.press('Meta+Shift+t');
  await expect(tabs.getByRole('tab')).toHaveText([/Thêm sách/, /Danh sách sách/]);
  await expect(
    page.getByRole('combobox', { name: 'Địa chỉ' }).filter({ visible: true }),
  ).toHaveText('{{host}}/books?page={{page}}&size=20&sort=price');
});

const tabs = (page: Page) => page.getByRole('tablist').first().getByRole('tab');
const selected = (page: Page) => page.getByRole('tab', { selected: true }).first();
const row = (page: Page, name: string) => page.getByRole('treeitem', { name });

/** Mở mỗi request trong một tab riêng, như người dùng đã tắt chế độ mở tạm. */
async function openMany(
  { add, call }: TestWorkspace,
  openApp: () => Promise<Page>,
  names: string[],
): Promise<Page> {
  const settings = await call('settings.get', {});
  await call('settings.set', { settings: { ...settings, previewTabs: false } });
  const collection = await add({ kind: 'collection', ...blankCollection('Kho') });
  for (const name of names) {
    await add(
      { kind: 'request', ...blankRequest({ name, url: `/${name}` }) },
      { parent: collection },
    );
  }
  const page = await openApp();
  await row(page, 'Kho').click();
  for (const name of names) await row(page, name).click();
  await expect(tabs(page)).toHaveCount(names.length);
  return page;
}

test('25 tab: tìm đúng tab, ghim, đóng hết trừ tab ghim, mở lại tab vừa đóng', async ({
  openApp,
  workspace,
}) => {
  const names = Array.from({ length: 25 }, (_, index) => `Trang ${index + 10}`);
  const page = await openMany(workspace, openApp, names);
  // Tab đang xem ở tận cuối hàng mà vẫn nhìn thấy.
  await expect(selected(page)).toHaveText(/Trang 34/);
  await expect(selected(page)).toBeInViewport({ ratio: 0.9 });

  await page.keyboard.press('Meta+Shift+a');
  await page.keyboard.type('trang 17');
  await page.keyboard.press('Enter');
  await expect(selected(page)).toHaveText(/Trang 17/);
  await expect(selected(page)).toBeInViewport({ ratio: 0.9 });
  await expect(selected(page)).toBeFocused();

  await selected(page).click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Ghim tab' }).click();
  await expect(tabs(page).first()).toHaveText(/Trang 17/);
  await selected(page).click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Đóng tất cả' }).click();
  await expect(tabs(page)).toHaveText([/Trang 17/]);

  await page.keyboard.press('Meta+Shift+t');
  await expect(tabs(page)).toHaveCount(2);
  const back = await selected(page).textContent();

  await openApp();
  await expect(tabs(page)).toHaveText([/Trang 17/, back ?? '']);
  await page.getByRole('button', { name: 'Tìm trong các tab' }).click();
  await expect(page.getByRole('option')).toHaveCount(25);
  await page.getByRole('option', { name: /Trang 12/ }).click();
  await expect(selected(page)).toHaveText(/Trang 12/);
});

test('Ctrl+Tab đi theo thứ tự vừa xem, giữ phím thì đi tiếp', async ({ openApp, workspace }) => {
  const page = await openMany(workspace, openApp, ['A1', 'B2', 'C3']);
  await page.keyboard.press('Control+Tab');
  await expect(selected(page)).toHaveText(/B2/);
  await page.keyboard.press('Control+Tab');
  await expect(selected(page)).toHaveText(/C3/);
  await page.keyboard.down('Control');
  await page.keyboard.press('Tab');
  await page.keyboard.press('Tab');
  await expect(page.getByRole('option', { selected: true })).toHaveText(/A1/);
  await page.keyboard.up('Control');
  await expect(selected(page)).toHaveText(/A1/);
});

test('hai tab trùng tên thì mang thêm tên folder; bản nhân đôi đóng tab rồi vẫn còn trong Nháp', async ({
  openApp,
  workspace,
}) => {
  const { add } = workspace;
  const collection = await add({ kind: 'collection', ...blankCollection('Kho') });
  for (const name of ['Cũ', 'Mới']) {
    const parent = await add({ kind: 'folder', ...blankFolder(name) }, { parent: collection });
    await add({ kind: 'request', ...blankRequest({ name: 'Xem' }) }, { parent });
  }
  const page = await openApp();
  await row(page, 'Kho').click();
  await row(page, 'Cũ').click();
  await row(page, 'Mới').click();
  await row(page, 'Xem').first().dblclick();
  await expect(tabs(page)).toHaveText(['GETXem']);
  await row(page, 'Xem').last().dblclick();
  await expect(tabs(page)).toHaveText(['GETXemCũ', 'GETXemMới']);

  await selected(page).click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Nhân đôi tab' }).click();
  await expect(selected(page)).toHaveText(/Xem \(bản sao\)/);
  await page.keyboard.press('Meta+w');
  await expect(tabs(page)).toHaveText(['GETXemCũ', 'GETXemMới']);
  await expect(row(page, 'Xem (bản sao)')).toBeVisible();
});

test('không hỏi khi đóng thì giữ bản nháp, mở lại tab là thấy tiếp', async ({
  openApp,
  workspace,
}) => {
  const settings = await workspace.call('settings.get', {});
  await workspace.call('settings.set', { settings: { ...settings, confirmClose: false } });
  const page = await openApp();
  await page.keyboard.press('Meta+t');
  await page.getByRole('combobox', { name: 'Địa chỉ' }).click();
  await page.keyboard.type('https://a.test/dang-do');
  await page.keyboard.press('Meta+w');
  await expect(tabs(page)).toHaveCount(0);
  await openApp();
  await page.keyboard.press('Meta+Shift+t');
  await expect(selected(page)).toHaveText(/dang-do/);
});

test('tab đang xem luôn trong tầm mắt, tên dài không che cả cửa sổ', async ({
  openApp,
  workspace,
}) => {
  const names = Array.from({ length: 14 }, (_, index) => `Trang ${index + 10}`);
  const collection = await workspace.add({ kind: 'collection', ...blankCollection('Dài') });
  const url = `https://a.test/?q=${'x'.repeat(6000)}`;
  const long = blankRequest({ name: 'Rất dài', url });
  await workspace.add({ kind: 'request', ...long }, { parent: collection });
  const page = await openMany(workspace, openApp, names);
  await page.setViewportSize({ width: 900, height: 700 });
  await expect(selected(page)).toBeInViewport({ ratio: 0.9 });

  await row(page, 'Dài').click();
  await row(page, 'Rất dài').click();
  await selected(page).focus();
  await page.waitForTimeout(700);
  const about = page.getByText(/^GET https:\/\/a\.test/).filter({ visible: true });
  await expect(about).toHaveCount(0);
  await selected(page).hover();
  await expect(about).toBeVisible();
  expect((await about.boundingBox())?.height).toBeLessThan(90);
});

test('lui và tới giữa những tab đã xem, mở lại app thì bắt đầu lại', async ({
  openApp,
  workspace,
}) => {
  const page = await openMany(workspace, openApp, ['A1', 'B2', 'C3']);
  const back = page.getByRole('button', { name: 'Lui về tab đã xem trước đó' });
  const forward = page.getByRole('button', { name: 'Tới tab vừa lui khỏi' });
  await expect(forward).toBeDisabled();
  await back.click();
  await expect(selected(page)).toHaveText(/B2/);
  await page.keyboard.press('Meta+Alt+ArrowLeft');
  await expect(selected(page)).toHaveText(/A1/);
  await expect(back).toBeDisabled();
  await page.keyboard.press('Meta+Alt+ArrowRight');
  await expect(selected(page)).toHaveText(/B2/);
  await openApp();
  await expect(back).toBeDisabled();
});
