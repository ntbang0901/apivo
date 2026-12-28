import type { Locator, Page } from '@playwright/test';
import { expect, test } from './app';

const card = (page: Page, name: string) => page.getByRole('dialog', { name, exact: true });
const next = (page: Page) => page.getByRole('button', { name: /^(Next|Done)$/ });
const ring = (page: Page) => page.locator('[data-tour-ring]');
const tree = (page: Page) => page.getByRole('region', { name: 'Collections' });

/** Viền sáng ôm trọn chỗ này. */
async function rings(page: Page, place: Locator) {
  await expect(async () => {
    const [outer, inner] = [await ring(page).boundingBox(), await place.boundingBox()];
    if (!outer || !inner) throw new Error('chưa thấy viền hoặc chỗ được chỉ');
    expect(outer.x).toBeLessThanOrEqual(inner.x + 1);
    expect(outer.y).toBeLessThanOrEqual(inner.y + 1);
    expect(outer.x + outer.width).toBeGreaterThanOrEqual(inner.x + inner.width - 1);
    expect(outer.y + outer.height).toBeGreaterThanOrEqual(inner.y + inner.height - 1);
  }).toPass({ timeout: 5000 });
}

async function fromPalette(page: Page) {
  await page.keyboard.press('Meta+k');
  await page.keyboard.type('Dạo một vòng');
  await page.keyboard.press('Enter');
}

test('chỉ lần lượt năm chỗ thật, mở chỗ đang cất và đi được bằng bàn phím', async ({
  openApp,
  page,
}) => {
  await openApp();
  await page.getByRole('button', { name: 'Thanh bên' }).click();
  await expect(tree(page)).toBeHidden();

  await fromPalette(page);
  await expect(card(page, 'Thanh bên')).toBeVisible();
  await expect(tree(page)).toBeVisible();
  for (const name of ['Địa chỉ và nút Gửi', 'Môi trường', 'Response', 'Bảng lệnh']) {
    await expect(next(page)).toBeFocused();
    await page.keyboard.press('Enter');
    await expect(card(page, name)).toBeVisible();
    await expect(ring(page)).toHaveCount(1);
    await expect(ring(page)).toBeInViewport({ ratio: 1 });
  }
  await page.getByRole('button', { name: 'Back' }).click();
  await expect(card(page, 'Response')).toBeVisible();
  await next(page).click();
  await expect(next(page)).toBeFocused();
  await page.keyboard.press('Enter');
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await expect(ring(page)).toHaveCount(0);
  // Dạo xong thì gõ phím tiếp được ngay trong khung soạn.
  await expect(page.locator('[data-tabset] :focus')).toHaveCount(1);
});

test('mở bảng lệnh giữa lúc dạo thì thẻ nằm sau bảng lệnh', async ({ openApp, page }) => {
  await openApp();
  await fromPalette(page);
  const box = await card(page, 'Thanh bên').boundingBox();
  await page.keyboard.press('Meta+k');
  await expect(page.getByRole('combobox', { name: /^Find a request/ })).toBeFocused();
  const { x, y } = box ?? { x: 0, y: 0 };
  const onTop = await page.evaluate(
    ([x, y]) => document.elementFromPoint(x, y)?.closest('[role="dialog"]')?.textContent ?? '',
    [x + 20, y + 20] as const,
  );
  expect(onTop).not.toContain('Thanh bên');
});

test('chuyển tab hay đổi cỡ cửa sổ thì vẫn chỉ đúng chỗ, đóng thứ đang chỉ thì kết thúc', async ({
  openApp,
  page,
}) => {
  await openApp();
  await page.keyboard.press('Meta+t');
  await fromPalette(page);
  await next(page).click();
  const address = card(page, 'Địa chỉ và nút Gửi');
  const shownAddress = page.getByRole('combobox', { name: 'Địa chỉ' }).filter({ visible: true });
  await expect(address).toBeVisible();

  await page.keyboard.press('Meta+t');
  await expect(address).toBeVisible();
  await rings(page, shownAddress);

  await page.setViewportSize({ width: 880, height: 600 });
  await expect(address).toBeInViewport();
  await rings(page, shownAddress);

  await page.keyboard.press('Meta+w');
  await page.keyboard.press('Meta+w');
  await expect(address).toHaveCount(0);
  await expect(ring(page)).toHaveCount(0);
});

test('cửa sổ hẹp mở thanh bên đè lên để chỉ, Esc là thôi dạo', async ({ openApp, page }) => {
  // Hẹp dưới 640 thì thanh bên mới phải nằm đè lên.
  await page.setViewportSize({ width: 620, height: 560 });
  await openApp();
  await fromPalette(page);
  await expect(card(page, 'Thanh bên')).toBeVisible();
  await rings(page, tree(page));
  await next(page).click();
  await expect(card(page, 'Địa chỉ và nút Gửi')).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(page.getByRole('dialog')).toHaveCount(0);
});

test('cửa sổ nhỏ nhất với cỡ giao diện 150% thì thẻ nào cũng nằm trọn trong cửa sổ', async ({
  openApp,
  page,
}) => {
  // Phóng 150% trong app thật là trang chỉ còn chừng này.
  await page.setViewportSize({ width: 587, height: 373 });
  await openApp();
  await fromPalette(page);
  for (const name of ['Thanh bên', 'Địa chỉ và nút Gửi', 'Môi trường', 'Response', 'Bảng lệnh']) {
    await expect(card(page, name)).toBeInViewport({ ratio: 1 });
    // Thanh bên ở cỡ này nằm đè lên, còn đó thì nó che đúng những chỗ chỉ tiếp theo.
    await expect(tree(page)).toBeVisible({ visible: name === 'Thanh bên' });
    await next(page).click();
  }
});

test.describe('người mới', () => {
  test.use({ firstRun: true });

  test('được mời dạo một lần sau response đầu tiên', async ({ bridge, page }) => {
    await page.goto(bridge.url);
    await page.getByRole('button', { name: 'Skipped' }).click();
    await page.getByRole('textbox', { name: 'Paste a URL or a cURL command' }).press('Enter');
    const address = page.getByRole('combobox', { name: 'Địa chỉ' });
    const sample = await bridge.call('intro.sample');
    await address.fill(`${sample.url}/xin-chao`);
    await expect(page.getByRole('button', { name: 'Dạo một vòng' })).toHaveCount(0);
    await page.keyboard.press('Meta+Enter');
    await page.getByRole('button', { name: 'Dạo một vòng' }).click();
    await expect(card(page, 'Thanh bên')).toBeVisible();
    // Chưa bấm vào khung nào vẫn chỉ được địa chỉ và response.
    await next(page).click();
    await expect(card(page, 'Địa chỉ và nút Gửi')).toBeVisible();
    await next(page).click();
    await next(page).click();
    await expect(card(page, 'Response')).toBeVisible();
    await rings(page, page.getByText('200 OK').filter({ visible: true }));
    await page.keyboard.press('Escape');

    await page.reload();
    await page.getByRole('button', { name: 'Gửi', exact: true }).click();
    await expect(page.getByText('200 OK').filter({ visible: true })).toBeVisible();
    await expect(page.getByRole('button', { name: 'Dạo một vòng' })).toHaveCount(0);
  });

  test('đã tự dạo từ màn chào thì response đầu tiên không kéo theo lời mời', async ({
    bridge,
    page,
    server,
  }) => {
    await page.goto(bridge.url);
    await page.getByRole('button', { name: 'Skipped' }).click();
    await page.getByRole('button', { name: 'Dạo một vòng' }).click();
    await expect(card(page, 'Thanh bên')).toBeVisible();
    await page.keyboard.press('Escape');
    await page.getByRole('combobox', { name: 'Địa chỉ' }).fill(`${server.url}/books`);
    await page.keyboard.press('Meta+Enter');
    await expect(page.getByText('200 OK').filter({ visible: true })).toBeVisible();
    await expect(page.getByRole('button', { name: 'Dạo một vòng' })).toHaveCount(0);
    // Cài đặt được ghi sau một nhịp, đọc ngay thì có thể còn là bản cũ.
    await expect.poll(async () => (await bridge.call('settings.get')).intro.tourDue).toBe(false);
  });
});
