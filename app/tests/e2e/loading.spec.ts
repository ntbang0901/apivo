import type { Page } from '@playwright/test';
import { expect, test } from './app';
import { fillSample } from './sample';

/** Đếm số lần một thứ báo đang chờ hiện ra mắt người dùng, xét ở từng khung hình. */
async function watchWaiting(page: Page) {
  await page.addInitScript(() => {
    const seen = new WeakSet<Element>();
    const state = window as unknown as { waited: string[] };
    state.waited = [];
    const look = () => {
      for (const one of document.querySelectorAll<HTMLElement>('[data-waiting], #boot')) {
        if (seen.has(one) || !one.checkVisibility({ visibilityProperty: true })) continue;
        seen.add(one);
        state.waited.push(one.dataset.waiting ?? one.id);
      }
      requestAnimationFrame(look);
    };
    requestAnimationFrame(look);
  });
  return () => page.evaluate(() => (window as unknown as { waited: string[] }).waited);
}

test('việc xong dưới 200 ms thì chỉ có vạch chạy, việc lâu thì có thêm nút Hủy và thời gian', async ({
  openApp,
  page,
  server,
  workspace,
}) => {
  await fillSample(workspace, server.url);
  const waited = await watchWaiting(page);
  await openApp();
  // Máy đang bận thì mở app có thể lâu thật, lúc đó màn khởi động hiện ra là đúng.
  const ready = await page.evaluate(() => performance.now());
  const before = (await waited()).filter((one) => one !== 'boot' || ready < 250);

  await page.keyboard.press('Meta+t');
  await page.keyboard.type(`${server.url}/books`);
  await page.keyboard.press('Enter');
  await expect(page.getByText('200 OK').filter({ visible: true })).toBeVisible();
  await page.waitForTimeout(400);
  expect([...before, ...(await waited()).slice(before.length)]).toEqual(['bar']);

  await page.getByRole('combobox', { name: 'Địa chỉ' }).fill(`${server.url}/slow?ms=1500`);
  await page.keyboard.press('Meta+Enter');
  await expect(page.locator('[data-waiting="bar"]')).toBeVisible();
  // Response cũ vẫn ở đó trong lúc chờ, cùng nút Hủy và thời gian đang trôi.
  await expect(page.getByRole('button', { name: /^Hủy/ })).toContainText(' s');
  await expect(page.getByText('200 OK').filter({ visible: true })).toBeVisible();
});

test('giảm chuyển động thì vẫn biết đang chờ mà không có gì lặp', async ({
  openApp,
  page,
  server,
}) => {
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await openApp();
  await page.keyboard.press('Meta+t');
  await page.keyboard.type(`${server.url}/slow?ms=3000`);
  await page.keyboard.press('Enter');
  await expect(page.getByRole('status').filter({ hasText: 'Đã gửi' })).toBeVisible();
  await expect(page.locator('[data-waiting="bar"]')).toBeVisible();
  const endless = await page.evaluate(
    () =>
      document
        .getAnimations()
        .filter((one) => one.effect?.getComputedTiming().iterations === Number.POSITIVE_INFINITY)
        .length,
  );
  expect(endless).toBe(0);
});
