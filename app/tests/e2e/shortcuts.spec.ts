import type { Page } from '@playwright/test';
import { blankBody, blankCollection, blankRequest } from '../../src/state/blank';
import { expect, test } from './app';
import { fillSample } from './sample';

const selected = (page: Page, name: string) =>
  expect(page.getByRole('tab', { name: new RegExp(`^${name}`) }).first()).toHaveAttribute(
    'aria-selected',
    'true',
  );

test("number keys open each editor section, with Shift the response's", async ({
  openApp,
  server,
}) => {
  const page = await openApp();
  await page.keyboard.press('Meta+t');
  await page.keyboard.type(`${server.url}/books`);
  const sections = page.getByRole('tablist').filter({ hasText: 'Params' }).getByRole('tab');
  const count = await sections.count();
  expect(count).toBeGreaterThan(3);
  for (let index = 0; index < Math.min(count, 9); index++) {
    await page.keyboard.press(`Control+Digit${index + 1}`);
    await expect(sections.nth(index)).toHaveAttribute('aria-selected', 'true');
  }
  await page.keyboard.press('Meta+Enter');
  await expect(page.getByText('200 OK').filter({ visible: true })).toBeVisible();
  const last = await sections.nth(Math.min(count, 9) - 1).getAttribute('aria-selected');
  const answers = page.getByRole('tablist').filter({ hasText: 'Cookies' }).getByRole('tab');
  await page.keyboard.press('Control+Shift+Digit2');
  await expect(answers.nth(1)).toHaveAttribute('aria-selected', 'true');
  expect(last).toBe('true');
});

test('closes at once without asking, and reopening still has unsaved text', async ({
  openApp,
  workspace,
  server,
}) => {
  await fillSample(workspace, server.url);
  const page = await openApp();
  await page.getByRole('treeitem', { name: /API cửa hàng/ }).click();
  await page.getByRole('treeitem', { name: /Đăng nhập/ }).click();
  const address = page.getByRole('combobox', { name: 'URL' }).filter({ visible: true });
  await address.click();
  await page.keyboard.press('End');
  await page.keyboard.type('/dang-sua');
  await page.keyboard.press('Meta+Alt+KeyW');
  await expect(address).toHaveCount(0);
  await expect(page.getByRole('alertdialog')).toHaveCount(0);
  await page.getByRole('treeitem', { name: /Đăng nhập/ }).click();
  await expect(address).toContainText('/dang-sua');
});

test('copy cURL and open the shortcut sheet by keys only', async ({
  openApp,
  workspace,
  server,
}) => {
  await fillSample(workspace, server.url);
  const page = await openApp();
  await page.evaluate(() => {
    const copied: string[] = [];
    Object.assign(window, { copied });
    navigator.clipboard.writeText = async (text) => void copied.push(text);
  });
  await page.getByRole('treeitem', { name: /API cửa hàng/ }).click();
  await page.getByRole('treeitem', { name: /Đăng nhập/ }).click();
  await page.keyboard.press('Meta+Shift+KeyC');
  await expect(page.getByText('cURL command copied')).toBeVisible();
  const copied = await page.evaluate(() => (window as unknown as { copied: string[] }).copied);
  expect(copied[0]).toContain(`curl --location '${server.url}/login'`);
  await page.keyboard.press('Meta+Slash');
  await selected(page, 'Settings');
});

test('copy diagnostics from the command palette without sent addresses', async ({
  openApp,
  server,
}) => {
  const page = await openApp();
  await page.evaluate(() => {
    const copied: string[] = [];
    Object.assign(window, { copied });
    navigator.clipboard.writeText = async (text) => void copied.push(text);
  });
  await page.keyboard.press('Meta+t');
  await page.keyboard.type(`${server.url}/books?khoa=rieng-cua-toi`);
  await page.keyboard.press('Meta+Enter');
  await expect(page.getByText('200 OK').filter({ visible: true })).toBeVisible();
  await page.keyboard.press('ControlOrMeta+Shift+P');
  const search = page.getByRole('dialog', { name: 'Quick search' }).getByRole('combobox');
  await search.fill('> Copy diagnostics');
  await page.keyboard.press('Enter');
  await expect(page.getByText('Diagnostics copied').first()).toBeVisible();
  const copied = await page.evaluate(() => (window as unknown as { copied: string[] }).copied);
  expect(copied[0]).toMatch(/^- apivo: \d+\.\d+\.\d+ beta\n- System: /);
  expect(copied[0]).toContain('app opened');
  expect(copied[0]).not.toContain('rieng-cua-toi');
  expect(copied[0]).not.toContain(server.url);
});

test('jump between request and response, even with one half hidden', async ({
  openApp,
  server,
}) => {
  const page = await openApp();
  await page.keyboard.press('Meta+t');
  await page.keyboard.type(`${server.url}/books`);
  await page.keyboard.press('Meta+Enter');
  await expect(page.getByText('200 OK').filter({ visible: true })).toBeVisible();
  const run = async (name: string) => {
    await page.keyboard.press('ControlOrMeta+Shift+P');
    const search = page.getByRole('dialog', { name: 'Quick search' }).getByRole('combobox');
    await search.fill(`> ${name}`);
    await page.keyboard.press('Enter');
  };
  const half = (name: string) => page.locator(`[data-half="${name}"]:focus-within`);
  await run('Go to response');
  await expect(half('response')).toHaveCount(1);
  await run('Go to request');
  await expect(half('request')).toHaveCount(1);
  await page.keyboard.press('Meta+Alt+Digit1');
  await expect(page.locator('[data-half="response"]')).toHaveCount(0);
  await run('Go to response');
  await expect(half('response')).toHaveCount(1);
});

test('create and close tabs by key wherever the cursor is', async ({
  openApp,
  workspace,
  server,
}) => {
  const parent = await workspace.add({ kind: 'collection', ...blankCollection('Kho') });
  const body = { ...blankBody(), type: 'json' as const, text: '{"a":1}' };
  const request = blankRequest({ name: 'Danh sách sách', url: `${server.url}/books`, body });
  await workspace.add({ kind: 'request', ...request }, { parent });
  const page = await openApp();
  await page.getByRole('treeitem', { name: 'Kho' }).click();
  const row = page.getByRole('treeitem', { name: /Danh sách sách/ });
  await row.dblclick();
  const tabs = page.locator('[data-tab]');
  const mine = tabs.filter({ hasText: 'Danh sách sách' });
  await expect(tabs).toHaveCount(1);
  await page.keyboard.press('Meta+Enter');
  await expect(page.getByText('200 OK').filter({ visible: true })).toBeVisible();
  const add = await page.getByRole('button', { name: 'Create a new request' }).boundingBox();
  if (!add) throw new Error('no new request button');
  const editors = page.locator('.cm-content').filter({ visible: true });
  const places: Record<string, () => Promise<unknown>> = {
    'cây bên trái': () => row.click(),
    'hàng tab': () => mine.click(),
    'chỗ trống trên hàng tab': () => page.mouse.click(add.x + 90, add.y + 10),
    'ô địa chỉ': () =>
      page.getByRole('combobox', { name: 'URL' }).filter({ visible: true }).click(),
    'khung đọc response': () => editors.last().click(),
    'ô soạn body': async () => {
      await page.getByRole('tab', { name: /^Body/ }).first().click();
      await editors.first().click();
    },
    'mục của khung soạn': () =>
      page
        .getByRole('tab', { name: /^Headers/ })
        .first()
        .click(),
  };
  for (const [place, go] of Object.entries(places)) {
    await go();
    await page.keyboard.press('Meta+t');
    await expect(tabs, `create while on ${place}`).toHaveCount(2);
    await page.keyboard.press('Meta+w');
    await expect(tabs, `close while on ${place}`).toHaveCount(1);
    await expect(mine).toHaveAttribute('aria-selected', 'true');
    await go();
    await page.keyboard.press('Meta+Alt+w');
    await expect(tabs, `close without asking while on ${place}`).toHaveCount(0);
    await page.keyboard.press('Meta+Shift+t');
    await expect(mine, `reopen after closing from ${place}`).toHaveCount(1);
  }
});
