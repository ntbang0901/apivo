import type { Page } from '@playwright/test';
import { expect, test } from './app';
import { fillSample } from './sample';

const address = (page: Page) =>
  page.getByRole('combobox', { name: 'Địa chỉ' }).filter({ visible: true });
const send = (page: Page) => page.getByRole('button', { name: 'Gửi', exact: true });

async function openRequest(page: Page, name: RegExp): Promise<void> {
  const collection = page.getByRole('treeitem', { name: /API cửa hàng/ });
  if ((await collection.getAttribute('aria-expanded')) !== 'true') await collection.click();
  await page.getByRole('treeitem', { name }).dblclick();
}

test('gõ giá trị thử cho biến chưa khai báo, gửi được, rồi thêm nó vào môi trường', async ({
  openApp,
  workspace,
  server,
}) => {
  const { local } = await fillSample(workspace, server.url);
  await workspace.call('state.set', { key: 'environment', value: local });
  const page = await openApp();
  await openRequest(page, /Đăng nhập/);
  await address(page).click();
  await page.keyboard.press('End');
  await page.keyboard.type('?don={{mã đơn}}');
  await page.keyboard.press('Escape');

  await page.keyboard.press('ArrowLeft');
  await page.keyboard.press('Alt+Enter');
  const card = page.getByRole('dialog', { name: 'Biến mã đơn' });
  await expect(card.getByText('Chưa có biến này')).toBeVisible();
  await expect(card.getByRole('textbox', { name: 'Giá trị thử' })).toBeFocused();
  await page.keyboard.type('A 42');
  await page.keyboard.press('Enter');
  await expect(card).toBeHidden();
  await expect(address(page)).toBeFocused();

  await page.keyboard.press('Meta+Enter');
  await expect(page.getByText('200 OK')).toBeVisible();
  expect(server.received.at(-1)?.path).toBe('/login?don=A%2042');
  expect(await workspace.call('variables.local', { scope: local })).toHaveLength(1);

  await page.keyboard.press('Alt+Enter');
  await expect(card.getByText('Giá trị thử', { exact: true })).toBeVisible();
  await card.getByRole('button', { name: 'Máy tôi' }).click();
  await expect(page.getByText('Đã khai báo {{mã đơn}}')).toBeVisible();
  await send(page).click();
  await expect.poll(() => server.received.length).toBe(2);
  expect(server.received.at(-1)?.path).toBe('/login?don=A%2042');
  await address(page).click();
  await page.keyboard.press('End');
  await page.keyboard.press('ArrowLeft');
  await page.keyboard.press('Alt+Enter');
  await expect(card.getByText('Máy tôi')).toBeVisible();
});
