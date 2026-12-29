import type { Page } from '@playwright/test';
import { expect, test } from './app';

// Tracing snapshots the page after each action, which stalls frames by hundreds of ms on a busy machine.
// Typing latency is measured here, so it is off, and this test has its own file.
test.use({ trace: 'off' });

const body = (page: Page) =>
  page.getByRole('textbox', { name: 'Response body' }).filter({ visible: true });

/** `arrives`: a very large response only has a status code once fully received, and that does take long. */
async function get(page: Page, url: string, arrives = 5000) {
  await page.keyboard.press('Meta+t');
  await expect(page.getByRole('combobox', { name: 'URL' }).filter({ visible: true })).toBeFocused();
  await page.keyboard.type(url);
  await page.keyboard.press('Enter');
  const status = page.getByText('200 OK').filter({ visible: true });
  await expect(status).toBeVisible({ timeout: arrives });
}

test('a 30 MB response still scrolls, searches and types without lag', async ({
  openApp,
  server,
}) => {
  test.setTimeout(240_000);
  const page = await openApp();
  await get(page, `${server.url}/large?mb=30`, 30_000);
  await expect(body(page)).toContainText('"title": "Đơn hàng số 0"', { timeout: 20_000 });
  await expect(page.getByRole('button', { name: 'Color anyway' })).toBeVisible();

  await body(page).click();
  // While text is still pouring in, this key only goes to the end of what is there.
  await expect(async () => {
    await page.keyboard.press('Meta+ArrowDown');
    await expect(body(page)).toContainText('"cuối": "hết"', { timeout: 500 });
    // 30 MB poured in parts takes tens of seconds on a busy machine.
  }).toPass({ timeout: 90_000 });
  await page.keyboard.press('Meta+f');
  await page.keyboard.type('"id": 12345,');
  await expect(page.getByRole('search', { name: 'Search the body' })).toContainText('1/1', {
    timeout: 20_000,
  });
  await expect(body(page)).toContainText('Đơn hàng số 12345');

  const input = page.getByRole('combobox', { name: 'URL' }).filter({ visible: true });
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
