import type { Locator, Page } from '@playwright/test';
import { expect, test } from './app';

const card = (page: Page, name: string) => page.getByRole('dialog', { name, exact: true });
const next = (page: Page) => page.getByRole('button', { name: /^(Next|Done)$/ });
const ring = (page: Page) => page.locator('[data-tour-ring]');
const tree = (page: Page) => page.getByRole('region', { name: 'Collections' });

/** The highlight covers this place completely. */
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
  await page.keyboard.type('Take a tour');
  await page.keyboard.press('Enter');
}

test('points at five real places in turn, opening hidden ones, walkable by keyboard', async ({
  openApp,
  page,
}) => {
  await openApp();
  await page.getByRole('button', { name: 'Sidebar' }).click();
  await expect(tree(page)).toBeHidden();

  await fromPalette(page);
  await expect(card(page, 'Sidebar')).toBeVisible();
  await expect(tree(page)).toBeVisible();
  for (const name of ['URL bar and Send', 'Environments', 'Response', 'Command palette']) {
    await expect(next(page)).toBeFocused();
    await page.keyboard.press('Enter');
    await expect(card(page, name)).toBeVisible();
    await expect(ring(page)).toHaveCount(1);
    await expect(ring(page)).toBeInViewport({ ratio: 1 });
  }
  await page.getByRole('button', { name: 'Back', exact: true }).click();
  await expect(card(page, 'Response')).toBeVisible();
  await next(page).click();
  await expect(next(page)).toBeFocused();
  await page.keyboard.press('Enter');
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await expect(ring(page)).toHaveCount(0);
  // After the tour you can type on in the editor.
  await expect(page.locator('[data-tabset] :focus')).toHaveCount(1);
});

test('opening the palette mid-tour puts the card behind it', async ({ openApp, page }) => {
  await openApp();
  await fromPalette(page);
  const box = await card(page, 'Sidebar').boundingBox();
  await page.keyboard.press('Meta+k');
  await expect(page.getByRole('combobox', { name: /^Search requests/ })).toBeFocused();
  const { x, y } = box ?? { x: 0, y: 0 };
  const onTop = await page.evaluate(
    ([x, y]) => document.elementFromPoint(x, y)?.closest('[role="dialog"]')?.textContent ?? '',
    [x + 20, y + 20] as const,
  );
  expect(onTop).not.toContain('Sidebar');
});

test('switching tabs or resizing keeps pointing right; closing the pointed thing ends it', async ({
  openApp,
  page,
}) => {
  await openApp();
  await page.keyboard.press('Meta+t');
  await fromPalette(page);
  await next(page).click();
  const address = card(page, 'URL bar and Send');
  const shownAddress = page.getByRole('combobox', { name: 'URL' }).filter({ visible: true });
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

test('a narrow window overlays the sidebar to point, and Esc ends the tour', async ({
  openApp,
  page,
}) => {
  // Narrower than 640 the right sidebar overlays.
  await page.setViewportSize({ width: 620, height: 560 });
  await openApp();
  await fromPalette(page);
  await expect(card(page, 'Sidebar')).toBeVisible();
  await rings(page, tree(page));
  await next(page).click();
  await expect(card(page, 'URL bar and Send')).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(page.getByRole('dialog')).toHaveCount(0);
});

test('in the smallest window at 150% interface size every card is inside the window', async ({
  openApp,
  page,
}) => {
  // At 150% in the real app the page only has this much left.
  await page.setViewportSize({ width: 587, height: 373 });
  await openApp();
  await fromPalette(page);
  for (const name of [
    'Sidebar',
    'URL bar and Send',
    'Environments',
    'Response',
    'Command palette',
  ]) {
    await expect(card(page, name)).toBeInViewport({ ratio: 1 });
    // The sidebar at this size overlays, and left open it covers the following stops.
    await expect(tree(page)).toBeVisible({ visible: name === 'Sidebar' });
    await next(page).click();
  }
});

test.describe('newcomers', () => {
  test.use({ firstRun: true });

  test('are offered a tour once after the first response', async ({ bridge, page }) => {
    await page.goto(bridge.url);
    await page.getByRole('button', { name: 'Skip' }).click();
    await page.getByRole('textbox', { name: 'Paste a URL or a cURL command' }).press('Enter');
    const address = page.getByRole('combobox', { name: 'URL' });
    const sample = await bridge.call('intro.sample');
    await address.fill(`${sample.url}/xin-chao`);
    await expect(page.getByRole('button', { name: 'Take a tour' })).toHaveCount(0);
    await page.keyboard.press('Meta+Enter');
    await page.getByRole('button', { name: 'Take a tour' }).click();
    await expect(card(page, 'Sidebar')).toBeVisible();
    // Without clicking into any pane it can still point at address and response.
    await next(page).click();
    await expect(card(page, 'URL bar and Send')).toBeVisible();
    await next(page).click();
    await next(page).click();
    await expect(card(page, 'Response')).toBeVisible();
    await rings(page, page.getByText('200 OK').filter({ visible: true }));
    await page.keyboard.press('Escape');

    await page.reload();
    await page.getByRole('button', { name: 'Send', exact: true }).click();
    await expect(page.getByText('200 OK').filter({ visible: true })).toBeVisible();
    await expect(page.getByRole('button', { name: 'Take a tour' })).toHaveCount(0);
  });

  test('having toured from the welcome screen, the first response brings no offer', async ({
    bridge,
    page,
    server,
  }) => {
    await page.goto(bridge.url);
    await page.getByRole('button', { name: 'Skip' }).click();
    await page.getByRole('button', { name: 'Take a tour' }).click();
    await expect(card(page, 'Sidebar')).toBeVisible();
    await page.keyboard.press('Escape');
    await page.getByRole('combobox', { name: 'URL' }).fill(`${server.url}/books`);
    await page.keyboard.press('Meta+Enter');
    await expect(page.getByText('200 OK').filter({ visible: true })).toBeVisible();
    await expect(page.getByRole('button', { name: 'Take a tour' })).toHaveCount(0);
    // Settings are written a tick late; reading at once may give the old value.
    await expect.poll(async () => (await bridge.call('settings.get')).intro.tourDue).toBe(false);
  });
});
