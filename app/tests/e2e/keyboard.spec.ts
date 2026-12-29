import type { Page } from '@playwright/test';
import { expect, test } from './app';
import { fillSample } from './sample';

/** Opens the labels, reads the one beside the wanted element and types it, as a user's eyes do. */
async function jumpTo(
  page: Page,
  role: 'button' | 'combobox' | 'textbox' | 'treeitem' | 'tab',
  name: string | RegExp,
) {
  const box = await page.getByRole(role, { name }).first().boundingBox();
  await page.keyboard.press('Meta+Semicolon');
  await expect(page.locator('[data-jump]')).toBeVisible();
  const label = await page.locator('[data-jump] [aria-hidden]').evaluateAll(
    (badges, { x, y }) => {
      const away = (badge: Element) => {
        const at = badge.getBoundingClientRect();
        return Math.hypot(at.left - x, at.top - y);
      };
      return badges.toSorted((a, b) => away(a) - away(b))[0]?.textContent ?? '';
    },
    { x: (box?.x ?? 0) - 2, y: (box?.y ?? 0) - 4 },
  );
  for (const letter of label) await page.keyboard.press(`Key${letter}`);
  await expect(page.locator('[data-jump]')).toHaveCount(0);
}

test('from opening the app to a finished send using only keyboard and labels', async ({
  openApp,
  server,
}) => {
  const page = await openApp();
  await jumpTo(page, 'button', /^Send a request/);
  const address = page.getByRole('combobox', { name: 'URL' });
  await expect(address).toBeVisible();
  await jumpTo(page, 'tab', 'Headers');
  await expect(page.getByRole('tab', { name: 'Headers' }).first()).toHaveAttribute(
    'aria-selected',
    'true',
  );
  await jumpTo(page, 'combobox', 'URL');
  await expect(address).toBeFocused();
  await page.keyboard.type(`${server.url}/books`);
  await jumpTo(page, 'button', /^Send$/);
  await expect(page.getByText('200 OK')).toBeVisible();
});

test('labels follow their places with large text; another key dismisses them and returns focus', async ({
  openApp,
  server,
  workspace,
}) => {
  await fillSample(workspace, server.url);
  const page = await openApp();
  for (let i = 0; i < 5; i++) await page.keyboard.press('Meta+Equal');
  await jumpTo(page, 'treeitem', /API cửa hàng/);
  await jumpTo(page, 'treeitem', /Đăng nhập/);
  const address = page.getByRole('combobox', { name: 'URL' });
  await jumpTo(page, 'combobox', 'URL');
  await expect(address).toBeFocused();
  await page.keyboard.press('Meta+Semicolon');
  await page.keyboard.press('Escape');
  await expect(page.locator('[data-jump]')).toHaveCount(0);
  await expect(address).toBeFocused();
  await page.keyboard.press('Meta+Semicolon');
  await page.keyboard.press('KeyZ');
  await expect(page.locator('[data-jump]')).toHaveCount(0);
  await expect(address).toHaveText('{{host}}/login');
});

test('with a dialog open the labels are only inside it', async ({ openApp }) => {
  const page = await openApp();
  await page.keyboard.press('Meta+t');
  await expect(page.getByRole('combobox', { name: 'URL' })).toBeFocused();
  await page.keyboard.type('https://a.test/x');
  await page.keyboard.press('Meta+s');
  const dialog = page.getByRole('dialog');
  await expect(dialog).toBeVisible();
  const inside = await dialog.boundingBox();
  await page.keyboard.press('Meta+Semicolon');
  const badges = page.locator('[data-jump] [aria-hidden]');
  await expect(badges.first()).toBeVisible();
  for (const badge of await badges.all()) {
    const box = await badge.boundingBox();
    expect(box?.x).toBeGreaterThan((inside?.x ?? 0) - 4);
    expect(box?.y).toBeGreaterThan((inside?.y ?? 0) - 6);
  }
  await page.keyboard.press('Escape');
  await expect(dialog).toBeVisible();
  await jumpTo(page, 'button', 'Cancel');
  await expect(dialog).toHaveCount(0);
});

test('one more tab adds only one label, and hidden close buttons take none', async ({
  openApp,
}) => {
  const page = await openApp();
  const count = async () => {
    await page.keyboard.press('Meta+;');
    const labels = page.locator('[data-jump] [aria-hidden="true"]');
    await expect(labels.first()).toBeVisible();
    const found = await labels.count();
    await page.keyboard.press('Escape');
    return found;
  };
  const tabs = page.getByRole('tablist').first().getByRole('tab');
  await page.keyboard.press('Meta+t');
  await expect(tabs).toHaveCount(1);
  await page.keyboard.press('Meta+t');
  await expect(tabs).toHaveCount(2);
  const before = await count();
  await page.keyboard.press('Meta+t');
  await expect(tabs).toHaveCount(3);
  expect(await count()).toBe(before + 1);
});
