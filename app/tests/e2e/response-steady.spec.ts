import type { Page } from '@playwright/test';
import { expect, test } from './app';

/** Ghi ở từng khung hình: chỗ đứng của từng mục, body có chữ hay không, và vạch chạy có hiện hay không. */
const watch = (page: Page) =>
  page.evaluate(() => {
    const frames: { tabs: string; hasText: boolean; hasBar: boolean }[] = [];
    Object.assign(window, { frames });
    const look = () => {
      const list = document.querySelector('[role=tablist][aria-label="Các mục của response"]');
      const tabs = [...(list?.querySelectorAll('[role=tab]') ?? [])].map((tab) => {
        const { left, top } = tab.getBoundingClientRect();
        return `${tab.firstChild?.textContent} ${Math.round(left)},${Math.round(top)}`;
      });
      frames.push({
        tabs: tabs.join(' | '),
        hasText: Boolean(document.querySelector('[data-response-row] ~ * .cm-line')?.textContent),
        hasBar: document.querySelector('[data-waiting="bar"]') !== null,
      });
      requestAnimationFrame(look);
    };
    requestAnimationFrame(look);
  });

const frames = (page: Page) =>
  page.evaluate(
    () =>
      (window as unknown as { frames: { tabs: string; hasText: boolean; hasBar: boolean }[] })
        .frames,
  );

const address = (page: Page) => page.getByRole('combobox', { name: 'URL' });
const tab = (page: Page, name: RegExp) =>
  page.getByRole('tablist', { name: 'Các mục của response' }).getByRole('tab', { name });

test('gửi lại thì hàng mục đứng yên, body không lúc nào trống, và vạch chạy hiện dù server trả lời ngay', async ({
  openApp,
  server,
}) => {
  const page = await openApp();
  await page.keyboard.press('Meta+t');
  await page.keyboard.insertText(`${server.url}/books`);
  await page.keyboard.press('Meta+Enter');
  await expect(page.getByRole('textbox', { name: 'Response body' })).toContainText('total');

  await watch(page);
  await page.keyboard.press('Meta+Enter');
  await expect(page.locator('[data-waiting="bar"]')).toBeVisible();
  await expect(page.locator('[data-waiting="bar"]')).toHaveCount(0);

  const seen = await frames(page);
  expect(new Set(seen.map(({ tabs }) => tabs)).size).toBe(1);
  expect(seen.filter(({ hasText }) => !hasText)).toEqual([]);
});

test('đang nhận thì vẫn đủ các mục ở đúng chỗ cũ, mục chưa có gì thì chưa mở được', async ({
  openApp,
  server,
}) => {
  const page = await openApp();
  await page.keyboard.press('Meta+t');
  await page.keyboard.insertText(`${server.url}/books`);
  await page.keyboard.press('Meta+Enter');
  await expect(tab(page, /^Cookies/)).toBeEnabled();
  const names = await page
    .getByRole('tablist', { name: 'Các mục của response' })
    .getByRole('tab')
    .evaluateAll((all) => all.map((one) => one.firstChild?.textContent));

  await address(page).fill(`${server.url}/nhat-ky`);
  await page.keyboard.press('Meta+Enter');
  await expect(page.getByRole('textbox', { name: 'Body being received' })).toContainText(
    '"dong":2',
  );
  await expect(page.locator('[data-waiting="bar"]')).toBeVisible();
  await expect(tab(page, /^Cookies/)).toBeDisabled();
  await expect(tab(page, /^Cookies/)).toHaveAttribute(
    'title',
    'Available once the response has arrived',
  );
  await tab(page, /^Headers/).click();
  await expect(tab(page, /^Headers/)).toHaveAttribute('aria-selected', 'true');
  expect(
    await page
      .getByRole('tablist', { name: 'Các mục của response' })
      .getByRole('tab')
      .evaluateAll((all) => all.map((one) => one.firstChild?.textContent)),
  ).toEqual(names);

  await page.getByRole('button', { name: /^Stop receiving/ }).click();
  await expect(tab(page, /^Cookies/)).toBeEnabled();
  await expect(page.locator('[data-waiting="bar"]')).toHaveCount(0);
});
