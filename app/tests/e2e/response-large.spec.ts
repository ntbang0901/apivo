import type { Page } from '@playwright/test';
import { expect, test } from './app';

// Ghi vết chụp lại trang theo từng thao tác, và việc chụp đó làm khung hình khựng hàng trăm mili
// giây khi máy đang bận. Ở đây đo độ trễ lúc gõ nên phải tắt, và test này đứng riêng một file.
test.use({ trace: 'off' });

const body = (page: Page) =>
  page.getByRole('textbox', { name: 'Body của response' }).filter({ visible: true });

/** `arrives`: response rất lớn thì nhận xong mới có mã trạng thái, và việc đó đúng là lâu. */
async function get(page: Page, url: string, arrives = 5000) {
  await page.keyboard.press('Meta+t');
  await expect(
    page.getByRole('combobox', { name: 'Địa chỉ' }).filter({ visible: true }),
  ).toBeFocused();
  await page.keyboard.type(url);
  await page.keyboard.press('Enter');
  const status = page.getByText('200 OK').filter({ visible: true });
  await expect(status).toBeVisible({ timeout: arrives });
}

test('response 30 MB vẫn cuộn, tìm được và gõ phím không trễ', async ({ openApp, server }) => {
  test.setTimeout(240_000);
  const page = await openApp();
  await get(page, `${server.url}/large?mb=30`, 30_000);
  await expect(body(page)).toContainText('"title": "Đơn hàng số 0"', { timeout: 20_000 });
  await expect(page.getByRole('button', { name: 'Vẫn tô màu' })).toBeVisible();

  await body(page).click();
  // Chữ còn đang đổ vào thì phím này chỉ đưa tới cuối phần đã có.
  await expect(async () => {
    await page.keyboard.press('Meta+ArrowDown');
    await expect(body(page)).toContainText('"cuối": "hết"', { timeout: 500 });
    // 30 MB đổ vào từng phần, máy đang bận thì mất hàng chục giây.
  }).toPass({ timeout: 90_000 });
  await page.keyboard.press('Meta+f');
  await page.keyboard.type('"id": 12345,');
  await expect(page.getByRole('search', { name: 'Tìm trong body' })).toContainText('1/1', {
    timeout: 20_000,
  });
  await expect(body(page)).toContainText('Đơn hàng số 12345');

  const input = page.getByRole('combobox', { name: 'Địa chỉ' }).filter({ visible: true });
  await input.click();
  await page.keyboard.press('Meta+ArrowRight');
  const longest = await page.evaluate(() => {
    const found = { longest: 0, last: performance.now() };
    Object.assign(window, { frames_: found });
    const tick = (now: number) => {
      found.longest = Math.max(found.longest, now - found.last);
      found.last = now;
      requestAnimationFrame(tick);
    };
    requestAnimationFrame(tick);
    return 0;
  });
  expect(longest).toBe(0);
  await page.keyboard.type('&q=gõ thử một đoạn khá dài', { delay: 20 });
  const stalled = await page.evaluate(
    () => (window as unknown as { frames_: { longest: number } }).frames_.longest,
  );
  expect(stalled).toBeLessThan(200);
});
