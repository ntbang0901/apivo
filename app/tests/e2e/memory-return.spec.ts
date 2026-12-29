import type { Page } from '@playwright/test';
import { expect, test } from './app';

const body = (page: Page) =>
  page.getByRole('textbox', { name: 'Response body' }).filter({ visible: true });

async function get(page: Page, url: string) {
  await page.keyboard.press('Meta+t');
  await expect(page.getByRole('combobox', { name: 'URL' }).filter({ visible: true })).toBeFocused();
  await page.keyboard.type(url);
  await page.keyboard.press('Enter');
  await expect(page.getByText('200 OK').filter({ visible: true })).toBeVisible({ timeout: 20_000 });
  await expect(body(page)).toBeVisible();
}

/** As when the user minimizes the window, or opens it again. */
const hide = (page: Page, hidden: boolean) =>
  page.evaluate(
    (state) => {
      Object.defineProperty(document, 'visibilityState', { configurable: true, get: () => state });
      document.dispatchEvent(new Event('visibilitychange'));
    },
    hidden ? 'hidden' : 'visible',
  );

/** The body text panes that are in the page, hidden tabs included. */
const mounted = (page: Page) => page.locator('[data-response-body] .cm-editor').count();

const scrolled = (page: Page) =>
  body(page).evaluate((text) => Math.round(text.closest('.cm-scroller')?.scrollTop ?? -1));

test('minimizing the window removes a hidden tab with a large body, and coming back keeps the reading place', async ({
  openApp,
  server,
}) => {
  test.setTimeout(90_000);
  const page = await openApp();
  await get(page, `${server.url}/large?mb=2`);
  await expect(body(page)).toContainText('Đơn hàng số 0');
  await get(page, `${server.url}/books?a`);
  await get(page, `${server.url}/books?b`);
  const tabs = page.getByRole('tablist', { name: 'Tabs' }).getByRole('tab');
  await tabs.nth(0).click();
  await expect(body(page)).toContainText('Đơn hàng số 0');

  // Folds the `tags` array of the first order, puts the cursor on the author name line, then scrolls down a
  // little. The first four foldable lines are the whole body, `items`, the first order, then its `tags`.
  await page.locator('[data-response-body] .cm-foldGutter').getByText('⌄').nth(3).click();
  await expect(body(page).locator('.cm-foldPlaceholder')).toHaveCount(1);
  await body(page).getByText('"name"').first().click();
  await body(page).evaluate((text) => {
    const scroller = text.closest('.cm-scroller') as Element;
    scroller.scrollTop = 120;
  });
  const active = page.locator('[data-response-body] .cm-activeLine').filter({ visible: true });
  await expect(active).toContainText('"name"');
  await expect.poll(() => scrolled(page)).toBe(120);

  await tabs.nth(1).click();
  await tabs.nth(2).click();
  expect(await mounted(page)).toBe(3);

  await hide(page, true);
  await expect.poll(() => mounted(page), { timeout: 15_000 }).toBe(2);
  await hide(page, false);

  await tabs.nth(0).click();
  await expect(body(page)).toContainText('Đơn hàng số 0');
  await expect(body(page).locator('.cm-foldPlaceholder')).toHaveCount(1);
  await expect(active).toContainText('"name"');
  await expect.poll(async () => Math.abs((await scrolled(page)) - 120)).toBeLessThan(10);
});
