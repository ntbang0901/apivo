import type { Page } from '@playwright/test';
import { blankCollection, blankFolder, blankRequest } from '../../src/state/blank';
import { expect, type TestWorkspace, test } from './app';
import { fillSample } from './sample';

test('one click opens a temporary tab, editing keeps it, closing asks to save', async ({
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

  await page.getByRole('combobox', { name: 'URL' }).click();
  await page.keyboard.press('Meta+ArrowRight');
  await page.keyboard.type('&sort=price');
  await page.getByRole('treeitem', { name: /Thêm sách/ }).click();
  await expect(tabs.getByRole('tab')).toHaveText([/Danh sách sách/, /Thêm sách/]);

  await tabs.getByRole('tab', { name: /Danh sách sách/ }).click();
  await page.keyboard.press('Meta+w');
  const dialog = page.getByRole('dialog');
  await expect(dialog).toContainText('Danh sách sách');
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(tabs.getByRole('tab')).toHaveText([/Thêm sách/]);

  await page.keyboard.press('Meta+Shift+t');
  await expect(tabs.getByRole('tab')).toHaveText([/Thêm sách/, /Danh sách sách/]);
  await expect(page.getByRole('combobox', { name: 'URL' }).filter({ visible: true })).toHaveText(
    '{{host}}/books?page={{page}}&size=20&sort=price',
  );
});

const tabs = (page: Page) => page.getByRole('tablist').first().getByRole('tab');
const selected = (page: Page) => page.getByRole('tab', { selected: true }).first();
const row = (page: Page, name: string) => page.getByRole('treeitem', { name });

/** Opens each request in its own tab, as a user who turned temporary tabs off. */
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

test('25 tabs: find the right one, pin, close all but pinned, reopen a closed one', async ({
  openApp,
  workspace,
}) => {
  const names = Array.from({ length: 25 }, (_, index) => `Trang ${index + 10}`);
  const page = await openMany(workspace, openApp, names);
  // The tab viewed is at the end of the row and still visible.
  await expect(selected(page)).toHaveText(/Trang 34/);
  await expect(selected(page)).toBeInViewport({ ratio: 0.9 });

  await page.keyboard.press('Meta+Shift+a');
  await page.keyboard.type('trang 17');
  await page.keyboard.press('Enter');
  await expect(selected(page)).toHaveText(/Trang 17/);
  await expect(selected(page)).toBeInViewport({ ratio: 0.9 });
  await expect(selected(page)).toBeFocused();

  await selected(page).click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Pin tab' }).click();
  await expect(tabs(page).first()).toHaveText(/Trang 17/);
  await selected(page).click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Close all' }).click();
  await expect(tabs(page)).toHaveText([/Trang 17/]);

  await page.keyboard.press('Meta+Shift+t');
  await expect(tabs(page)).toHaveCount(2);
  const back = await selected(page).textContent();

  await openApp();
  await expect(tabs(page)).toHaveText([/Trang 17/, back ?? '']);
  await page.getByRole('button', { name: 'Search tabs' }).click();
  await expect(page.getByRole('option')).toHaveCount(25);
  await page.getByRole('option', { name: /Trang 12/ }).click();
  await expect(selected(page)).toHaveText(/Trang 12/);
});

test('Ctrl+Tab goes by last viewed, holding the key walks on', async ({ openApp, workspace }) => {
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

test('two tabs of one name carry the folder name; a duplicate closed stays in Drafts', async ({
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
  await page.getByRole('menuitem', { name: 'Duplicate tab' }).click();
  await expect(selected(page)).toHaveText(/Xem \(copy\)/);
  await page.keyboard.press('Meta+w');
  await expect(tabs(page)).toHaveText(['GETXemCũ', 'GETXemMới']);
  await expect(row(page, 'Xem (copy)')).toBeVisible();
});

test('without asking on close the draft is kept, and reopening the tab shows it', async ({
  openApp,
  workspace,
}) => {
  const settings = await workspace.call('settings.get', {});
  await workspace.call('settings.set', { settings: { ...settings, confirmClose: false } });
  const page = await openApp();
  await page.keyboard.press('Meta+t');
  await page.getByRole('combobox', { name: 'URL' }).click();
  await page.keyboard.type('https://a.test/dang-do');
  await page.keyboard.press('Meta+w');
  await expect(tabs(page)).toHaveCount(0);
  await openApp();
  await page.keyboard.press('Meta+Shift+t');
  await expect(selected(page)).toHaveText(/dang-do/);
});

test('the viewed tab is always in view, and a long name does not cover the window', async ({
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

test('back and forward between viewed tabs, starting over after reopening the app', async ({
  openApp,
  workspace,
}) => {
  const page = await openMany(workspace, openApp, ['A1', 'B2', 'C3']);
  const back = page.getByRole('button', { name: 'Go back to the previous tab' });
  const forward = page.getByRole('button', { name: 'Go forward again' });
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

test('with many tabs open, every name still shows enough letters to tell the tabs apart', async ({
  openApp,
  workspace,
}) => {
  const names = ['searchBookTitles_1', 'New arrival', 'currentReaderBadge', 'signed-edition-list'];
  for (const place of ['Orders', 'Delivery', 'Invoices']) {
    const parent = await workspace.add({ kind: 'collection', ...blankCollection(place) });
    for (const name of names) {
      const method = name.startsWith('New') ? 'GET' : 'DELETE';
      await workspace.add(
        { kind: 'request', ...blankRequest({ name: `${name} ${place}`, method }) },
        { parent },
      );
    }
    // One name in every collection, so the tabs also carry the name of their place.
    await workspace.add({ kind: 'request', ...blankRequest({ name: 'New request' }) }, { parent });
  }
  const page = await openApp();
  await page.setViewportSize({ width: 1100, height: 760 });
  for (const place of ['Orders', 'Delivery', 'Invoices']) {
    await page.getByRole('treeitem', { name: place, exact: true }).click();
  }
  const rows = page.getByRole('treeitem', { name: /New (request|arrival)|_1|Badge|list/ });
  await expect(rows).toHaveCount(15);
  for (const row of await rows.all()) await row.dblclick();
  await page.keyboard.press('Meta+t');
  await page.keyboard.type('https://a.test/very/long/address/searchBookTitles');
  await expect(tabs(page)).toHaveCount(16);
  const shown = await page.locator('[data-tab]').evaluateAll((all) =>
    all.map((tab) => {
      const spans = [...tab.querySelectorAll<HTMLElement>('[data-method] ~ span')].filter(
        (span) => !span.classList.contains('sr-only') && !span.hasAttribute('data-method'),
      );
      return spans.map((span) => ({
        text: span.textContent,
        cut: span.scrollWidth > span.clientWidth + 1 || span.hasAttribute('data-cut'),
        width: span.clientWidth,
      }));
    }),
  );
  const unreadable = shown.flatMap((spans) =>
    spans.filter(({ cut, width }, at) => cut && width < (at === 0 ? 55 : 45)),
  );
  expect(shown.every((spans) => spans.length > 0)).toBe(true);
  expect(unreadable).toEqual([]);
});
