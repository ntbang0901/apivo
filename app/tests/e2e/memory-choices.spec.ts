import type { Page } from '@playwright/test';
import { blankCollection, blankField, blankRequest } from '../../src/state/blank';
import { expect, test } from './app';

/** Minimizes the window long enough for hidden tabs to be removed, then opens it again. */
async function rest(page: Page) {
  const state = (value: string) =>
    page.evaluate((next) => {
      Object.defineProperty(document, 'visibilityState', { configurable: true, get: () => next });
      document.dispatchEvent(new Event('visibilitychange'));
    }, value);
  await state('hidden');
  // Looks up by attribute, because lookup by role skips hidden tabs.
  await expect
    .poll(() => page.locator('[aria-label="Địa chỉ"]').count(), { timeout: 15_000 })
    .toBe(4);
  await state('visible');
}

const seen = (page: Page, role: 'tab' | 'radio' | 'button', name: string | RegExp) =>
  page.getByRole(role, { name }).filter({ visible: true });
const field = (page: Page, name: string) =>
  page.getByRole('searchbox', { name }).filter({ visible: true });

/** Every scrolled pane in the tab being viewed. */
const scrolls = (page: Page) =>
  page.evaluate(() =>
    [...document.querySelectorAll('[role=tabpanel] *')]
      .filter((one) => one.clientHeight > 0 && one.scrollTop > 0)
      .map((one) => Math.round(one.scrollTop)),
  );

test('a hidden tab removed while idle reopens with its filter text, scroll position and section intact', async ({
  openApp,
  server,
  workspace,
}) => {
  test.setTimeout(60_000);
  const shop = await workspace.add({ kind: 'collection', ...blankCollection('Cửa hàng') });
  const add = (name: string, more: object = {}) =>
    workspace.add(
      { kind: 'request', ...blankRequest({ name, url: `${server.url}/books`, ...more }) },
      { parent: shop },
    );
  const cases =
    "for (let i = 0; i < 60; i++) pm.test('ca ' + i, () => pm.expect(i % 2).to.eql(0));";
  await add('Có test', { scripts: { beforeRequest: '', afterResponse: cases } });
  const params = Array.from({ length: 50 }, (_, at) => blankField({ name: `p${at}`, value: '1' }));
  await add('Nhiều params', { params });
  for (const name of ['Một', 'Hai', 'Ba', 'Bốn']) await add(name);
  const page = await openApp();
  await page.getByRole('treeitem', { name: 'Cửa hàng' }).click();
  const open = (name: string) => page.getByRole('treeitem', { name }).dblclick();

  await open('Có test');
  await page.keyboard.press('Meta+Enter');
  await seen(page, 'tab', /^Test results/).click();
  await seen(page, 'radio', /^Failed/).click();
  await field(page, 'Search by name').fill('ca');
  const failed = page.getByText('ca 21', { exact: true });
  await failed.scrollIntoViewIfNeeded();
  await expect.poll(() => scrolls(page)).toHaveLength(1);
  const atTests = await scrolls(page);

  await open('Nhiều params');
  await seen(page, 'tab', /^Params/).click();
  const last = page.getByRole('combobox', { name: 'Name, row 41' }).filter({ visible: true });
  await last.scrollIntoViewIfNeeded();
  await expect.poll(() => scrolls(page)).toHaveLength(1);
  const atParams = await scrolls(page);
  await page.keyboard.press('Meta+Enter');
  await page
    .getByRole('tablist', { name: 'Response sections' })
    .getByRole('tab', { name: /^Headers/ })
    .filter({ visible: true })
    .click();
  await field(page, 'Search headers').fill('request');

  for (const name of ['Một', 'Hai', 'Ba', 'Bốn']) await open(name);
  await rest(page);

  await seen(page, 'tab', /Có test/).click();
  await expect(seen(page, 'tab', /^Test results/)).toHaveAttribute('aria-selected', 'true');
  await expect(seen(page, 'radio', /^Failed/)).toHaveAttribute('aria-checked', 'true');
  await expect(field(page, 'Search by name')).toHaveValue('ca');
  await expect(failed).toBeInViewport();
  expect(await scrolls(page)).toEqual(atTests);

  await seen(page, 'tab', /Nhiều params/).click();
  await expect(field(page, 'Search headers')).toHaveValue('request');
  await expect(last).toBeInViewport();
  expect(await scrolls(page)).toEqual(atParams);
});

test('choosing a section in one tab leaves another open tab on its own section', async ({
  openApp,
  server,
}) => {
  const page = await openApp();
  const get = async (path: string) => {
    await page.keyboard.press('Meta+t');
    await expect(
      page.getByRole('combobox', { name: 'URL' }).filter({ visible: true }),
    ).toBeFocused();
    await page.keyboard.type(server.url + path);
    await page.keyboard.press('Enter');
    await expect(page.getByText('200 OK').filter({ visible: true })).toBeVisible();
  };
  const answer = (name: RegExp) =>
    page
      .getByRole('tablist', { name: 'Response sections' })
      .getByRole('tab', { name })
      .filter({ visible: true });
  await get('/books?a');
  await get('/books?b');
  await answer(/^Network/).click();

  const tabs = page.getByRole('tablist', { name: 'Tabs' }).getByRole('tab');
  await tabs.nth(0).click();
  await expect(answer(/^Body/)).toHaveAttribute('aria-selected', 'true');
  await tabs.nth(1).click();
  await expect(answer(/^Network/)).toHaveAttribute('aria-selected', 'true');
});

test('switching to another tab and back leaves a long table where it was', async ({
  openApp,
  server,
  workspace,
}) => {
  const params = Array.from({ length: 50 }, (_, at) => blankField({ name: `p${at}`, value: '1' }));
  const request = blankRequest({ name: 'Nhiều params', url: `${server.url}/books`, params });
  const parent = await workspace.add({ kind: 'collection', ...blankCollection('Cửa hàng') });
  await workspace.add({ kind: 'request', ...request }, { parent });
  await workspace.add({ kind: 'request', ...blankRequest({ name: 'Khác' }) }, { parent });
  const page = await openApp();
  await page.getByRole('treeitem', { name: 'Cửa hàng' }).click();
  await page.getByRole('treeitem', { name: 'Nhiều params' }).dblclick();
  await seen(page, 'tab', /^Params/).click();
  const last = page.getByRole('combobox', { name: 'Name, row 41' }).filter({ visible: true });
  await last.scrollIntoViewIfNeeded();
  await expect.poll(() => scrolls(page)).toHaveLength(1);
  const before = await scrolls(page);
  await page.getByRole('treeitem', { name: 'Khác' }).dblclick();
  await expect(last).toHaveCount(0);
  await seen(page, 'tab', /Nhiều params/).click();
  await expect(last).toBeInViewport();
  expect(await scrolls(page)).toEqual(before);
});
