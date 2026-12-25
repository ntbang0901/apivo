import type { Page } from '@playwright/test';
import { expect, test } from './app';
import { fillSample } from './sample';

const address = (page: Page) =>
  page.getByRole('combobox', { name: 'Địa chỉ' }).filter({ visible: true });
const rows = (page: Page) => page.getByRole('option');

test('gõ một phần địa chỉ đã gửi rồi chọn bằng bàn phím, chưa chọn thì Enter vẫn gửi', async ({
  openApp,
  workspace,
  server,
}) => {
  await fillSample(workspace, server.url);
  const page = await openApp();
  await page.keyboard.press('Meta+t');
  for (const path of ['/echo?a=1', '/image?token=bi-mat-dai-lam', '/page']) {
    await address(page).fill(`${server.url}${path}`);
    await page.keyboard.press('Enter');
    await expect.poll(() => server.received.at(-1)?.path).toBe(path);
    await expect(page.getByText('200').filter({ visible: true }).first()).toBeVisible();
  }

  await page.keyboard.press('Meta+t');
  await address(page).pressSequentially('image');
  await expect(rows(page)).toHaveCount(1);
  await expect(rows(page)).toContainText('/image');
  await expect(rows(page)).toContainText('Lịch sử');
  await expect(rows(page)).not.toContainText('bi-mat');
  await page.keyboard.press('ArrowDown');
  await expect(rows(page)).toHaveAttribute('aria-selected', 'true');
  await page.keyboard.press('Enter');
  await expect(address(page)).toHaveValue(`${server.url}/image?token=bi-mat-dai-lam`);
  await expect(rows(page)).toHaveCount(0);

  const before = server.received.length;
  await address(page).fill(`${server.url}/ec`);
  await address(page).pressSequentially('ho');
  await expect(rows(page).first()).toBeVisible();
  await page.keyboard.press('Enter');
  await expect.poll(() => server.received.slice(before).map(({ path }) => path)).toEqual(['/echo']);
  await expect(rows(page)).toHaveCount(0);
});

test('chọn request trong collection thì có luôn body, params và biến của nó', async ({
  openApp,
  workspace,
  server,
}) => {
  await fillSample(workspace, server.url);
  const page = await openApp();
  await page.keyboard.press('Meta+t');
  await address(page).pressSequentially('books');
  const row = rows(page).filter({ hasText: 'POST' });
  await expect(row).toContainText('API cửa hàng / Sách');
  const box = await row.boundingBox();
  const send = await page.getByRole('button', { name: 'Gửi', exact: true }).boundingBox();
  expect(box && send && box.y >= send.y + send.height).toBe(true);
  await row.click();
  await expect(address(page)).toHaveValue('{{host}}/books');
  await expect(address(page)).toBeFocused();
  await expect(page.getByRole('navigation', { name: 'Nằm trong' })).toContainText('Sách');
  await page.getByRole('tab', { name: 'Body' }).first().click();
  await expect(page.getByText('Nhật ký trong tù')).toBeVisible();

  await address(page).focus();
  await page.keyboard.press('Meta+z');
  await expect(address(page)).toHaveValue('books');
  await page.keyboard.press('Escape');
  await expect(rows(page)).toHaveCount(0);
  await page.keyboard.type('/');
  await expect(rows(page).first()).toBeVisible();
});
