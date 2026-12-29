import type { Locator } from '@playwright/test';
import { expect, test } from './app';
import { fillSample } from './sample';

// The narrowest allowed window (880 px) at 150%.
test.use({ viewport: { width: 587, height: 573 } });

const overflow = (box: Locator) => box.evaluate((el) => el.scrollWidth - el.clientWidth);
const lines = (text: Locator) =>
  text.evaluate((el) => {
    const range = document.createRange();
    range.selectNodeContents(el);
    return new Set([...range.getClientRects()].map(({ top }) => Math.round(top))).size;
  });

test('narrow pane: the filter button stays in reach, the question and method read whole', async ({
  openApp,
  workspace,
  server,
}) => {
  const { login, create, collection } = await fillSample(workspace, server.url);
  const { ids } = await workspace.call('item.link', {
    ids: [create],
    place: { parent: collection },
  });
  const page = await openApp();
  const sidebar = page.getByRole('region', { name: 'Collections' });
  // In a narrow window the sidebar folds itself; pressing its section overlays it.
  const openTree = () => page.getByRole('button', { name: 'Sidebar', exact: true }).click();
  await openTree();
  await expect(page.getByRole('treeitem').first()).toBeVisible();
  const right = async (box: Locator) => {
    const { x = 0, width = 0 } = (await box.boundingBox()) ?? {};
    return x + width;
  };
  const button = page.getByRole('button', { name: 'Filters' });
  expect.soft(await right(button)).toBeLessThanOrEqual(await right(sidebar.locator('..')));

  await page.getByRole('treeitem', { name: /API cửa hàng/ }).click();
  await page.locator(`[data-key="${ids[0]}"]`).dblclick();
  const address = page.getByRole('combobox', { name: 'URL' }).filter({ visible: true });
  await address.press('Meta+ArrowRight');
  await page.keyboard.type('/x');
  const question = page.getByText(/from “Thêm sách”/);
  await expect(question).toBeVisible();
  expect.soft(await overflow(question)).toBeLessThanOrEqual(0);
  await page.getByRole('button', { name: 'Only here' }).click();

  await workspace.call('item.remove', { ids: [login] });
  await page.keyboard.press('Meta+k');
  await page.keyboard.type('open the trash');
  await page.keyboard.press('Enter');
  const trash = page.getByRole('listbox', { name: 'Trash' });
  await trash.getByRole('option', { name: /Đăng nhập/ }).click();
  expect.soft(await overflow(trash)).toBeLessThanOrEqual(0);
  expect.soft(await overflow(trash.getByText('Đăng nhập', { exact: true }))).toBeLessThanOrEqual(0);
  const methods = page.getByText('GET', { exact: true }).filter({ visible: true });
  for (const method of await methods.all()) expect.soft(await lines(method)).toBe(1);
});
