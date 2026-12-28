import type { Page } from '@playwright/test';
import { expect, test } from './app';
import { fillSample } from './sample';

/** Thứ báo đang chờ chỉ được hiện khi việc đã lâu hơn chừng này. */
const BEFORE = 200;

interface Sighting {
  what: string;
  at: number;
}

interface Watched {
  waited: Sighting[];
  /** Lúc bấm Enter gần nhất, và lúc kết quả của lần đó hiện ra. 0 là chưa. */
  sent: number;
  done: number;
}

/** Ghi lúc từng thứ báo đang chờ hiện ra mắt người dùng, xét ở từng khung hình. */
async function watchWaiting(page: Page) {
  await page.addInitScript(() => {
    const seen = new WeakSet<Element>();
    const state = window as unknown as Watched;
    Object.assign(state, { waited: [], sent: 0, done: 0 });
    addEventListener(
      'keydown',
      (event) => {
        if (event.key === 'Enter') Object.assign(state, { sent: performance.now(), done: 0 });
      },
      true,
    );
    const look = () => {
      for (const one of document.querySelectorAll<HTMLElement>('[data-waiting], #boot')) {
        if (seen.has(one) || !one.checkVisibility({ visibilityProperty: true })) continue;
        seen.add(one);
        state.waited.push({ what: one.dataset.waiting ?? one.id, at: performance.now() });
      }
      if (state.sent && !state.done && document.body?.textContent?.includes('200 OK')) {
        state.done = performance.now();
      }
      requestAnimationFrame(look);
    };
    requestAnimationFrame(look);
  });
  return () =>
    page.evaluate(() => {
      const { waited, sent, done } = window as unknown as Watched;
      return { waited, sent, done };
    });
}

/**
 * Những thứ hiện sai lúc: trước khi việc bắt đầu từ `start` đủ lâu, hay sau khi việc đã xong ở `end`.
 * Máy đang bận làm việc lâu thật thì hiện là đúng, nên không đếm theo việc có hiện hay không.
 */
const mistimed = (waited: Sighting[], start: number, end: number) =>
  waited.filter(({ what, at }) => what !== 'bar' && (at - start < BEFORE || (end > 0 && at > end)));

test('việc xong dưới 200 ms thì chỉ có vạch chạy, việc lâu thì có thêm nút Hủy và thời gian', async ({
  openApp,
  page,
  server,
  workspace,
}) => {
  await fillSample(workspace, server.url);
  const watched = await watchWaiting(page);
  await openApp();
  const ready = await page.evaluate(() => performance.now());
  const opening = (await watched()).waited;
  expect(mistimed(opening, 0, ready)).toEqual([]);

  await page.keyboard.press('Meta+t');
  // Đủ chậm để thứ hiện ngay lập tức lộ ra, đủ nhanh để không thứ nào được phép hiện.
  await page.keyboard.type(`${server.url}/slow?ms=100`);
  await page.keyboard.press('Enter');
  await expect(page.getByText('200 OK').filter({ visible: true })).toBeVisible();
  await page.waitForTimeout(400);
  const { waited, sent, done } = await watched();
  const sending = waited.slice(opening.length);
  expect(done).toBeGreaterThan(sent);
  expect(mistimed(sending, sent, done)).toEqual([]);
  expect(sending.filter(({ what }) => what === 'bar')).toHaveLength(1);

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
