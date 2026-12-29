import type { Locator, Page } from '@playwright/test';
import { blankCollection, blankRequest } from '../../src/state/blank';
import { expect, openSection, type TestWorkspace, test } from './app';
import { fillSample } from './sample';

const boxOf = async (target: Locator) => {
  const box = await target.boundingBox();
  if (!box) throw new Error(`no ${target}`);
  return box;
};
const middle = async (target: Locator) => {
  const { x, width } = await boxOf(target);
  return x + width / 2;
};
const sidebar = (page: Page) => page.getByTestId('sidebar');
const rail = (page: Page) => page.getByRole('navigation', { name: 'Main sections' });

async function set({ call }: TestWorkspace, more: object) {
  const settings = await call('settings.get', {});
  await call('settings.set', { settings: { ...settings, ...more } });
}

test('the search box is centered in the window, with or without the macOS window buttons', async ({
  openApp,
}) => {
  const page = await openApp();
  const palette = page.locator('[data-tour="palette"]');
  for (const width of [1512, 1100, 900]) {
    await page.setViewportSize({ width, height: 800 });
    for (const lights of [false, true]) {
      await page
        .locator('header[data-tauri-drag-region]')
        .evaluate((bar, on) => bar.toggleAttribute('data-traffic-lights', on), lights);
      const away = Math.abs((await middle(palette)) - width / 2);
      expect(away, `width ${width}, window buttons ${lights}`).toBeLessThanOrEqual(5);
    }
  }
});

test('the icon row is evenly spaced and does not overflow at the narrowest sidebar', async ({
  openApp,
}) => {
  const page = await openApp();
  const items = rail(page).getByRole('button');
  const lefts = async () => {
    const boxes = await Promise.all((await items.all()).map(boxOf));
    return boxes.map(({ x }) => x);
  };
  const [first = 0, ...rest] = await lefts();
  expect(rest.length).toBeGreaterThan(1);
  rest.forEach((x, index) => {
    expect(Math.abs(x - first - 41 * (index + 1))).toBeLessThanOrEqual(1);
  });

  const line = await boxOf(page.getByRole('separator', { name: 'Sidebar size' }));
  await page.mouse.move(line.x + line.width / 2, 300);
  await page.mouse.down();
  await page.mouse.move(120, 300, { steps: 4 });
  await page.mouse.up();
  await expect
    .poll(() => page.locator('#sidebar').evaluate((side) => (side as HTMLElement).offsetWidth))
    .toBe(200);
  const last = await boxOf(items.last());
  expect((await lefts())[0]).toBeGreaterThanOrEqual(0);
  expect(last.x + last.width).toBeLessThanOrEqual(200);
});

test('a short empty section still reads from the first line, and its button can be scrolled to', async ({
  openApp,
  page,
}) => {
  await page.setViewportSize({ width: 1200, height: 640 });
  await openApp();
  for (const name of ['Environments', 'Mocks', 'Data']) await openSection(page, name);
  for (const [id, title, action] of [
    ['mocks', 'No mocks yet', 'New mock…'],
    ['datasets', 'No datasets yet', 'Generate data…'],
  ] as const) {
    const section = sidebar(page).locator(`[data-section="${id}"]`);
    const top = await boxOf(section.locator('[data-body]'));
    const words = await boxOf(section.getByText(title, { exact: true }));
    expect(words.y - top.y, title).toBeGreaterThanOrEqual(0);
    expect(words.y - top.y, title).toBeLessThan(40);
    const button = section.getByRole('button', { name: action }).last();
    await button.scrollIntoViewIfNeeded();
    await expect(button).toBeInViewport({ ratio: 1 });
  }
});

test('with every section hidden there is a hint on getting them back', async ({ openApp }) => {
  const page = await openApp();
  const heads = sidebar(page).locator('[data-section] header');
  await expect(heads).not.toHaveCount(0);
  for (const name of (await heads.getByRole('button', { expanded: undefined }).allInnerTexts())
    .map((text) => text.trim().toLowerCase())
    .filter(Boolean)) {
    await rail(page).click({ button: 'right', position: { x: 2, y: 2 } });
    await page.getByRole('menuitem', { name: new RegExp(`^${name}`, 'i') }).click();
  }
  await expect(heads).toHaveCount(0);
  await expect(sidebar(page).getByText('Every section is hidden')).toBeVisible();
  await sidebar(page).getByRole('button', { name: 'Show all sections' }).click();
  await expect(sidebar(page).getByRole('button', { name: 'Environments' })).toBeVisible();
});

test("with the keyboard elsewhere the selected tree row is fainter than the open tab's row", async ({
  openApp,
  workspace,
}) => {
  const collection = await workspace.add({ kind: 'collection', ...blankCollection('Kho') });
  for (const name of ['Một', 'Hai']) {
    await workspace.add(
      { kind: 'request', ...blankRequest({ name, url: `/${name}` }) },
      { parent: collection },
    );
  }
  await set(workspace, { previewTabs: false });
  const page = await openApp();
  const row = (name: string) => page.getByRole('treeitem', { name: new RegExp(name) });
  const ground = (name: string) =>
    row(name).evaluate((element) => getComputedStyle(element).backgroundColor);
  await row('Kho').click();
  await row('Một').click();
  await row('Hai').click();
  await page.getByRole('tab', { name: /Một/ }).click();
  await page.getByRole('combobox', { name: 'URL' }).filter({ visible: true }).click();
  await expect(row('Hai')).toHaveAttribute('aria-selected', 'true');
  expect(await ground('Hai')).not.toBe(await ground('Một'));
  await page.getByRole('tree').focus();
  await expect.poll(async () => (await ground('Hai')) === (await ground('Một'))).toBe(true);
});

test('tabs in several rows: the visible row lines up with the buttons, and swapping sides scrolls nothing sideways', async ({
  openApp,
  workspace,
  server,
}) => {
  await fillSample(workspace, server.url);
  await set(workspace, { previewTabs: false, wrapTabs: true });
  const page = await openApp();
  const address = page.getByRole('combobox', { name: 'URL' }).filter({ visible: true });
  for (let at = 0; at < 24; at++) {
    await page.keyboard.press('Meta+t');
    await expect(address).toBeFocused();
    await page.keyboard.insertText(`https://b.example/things/number-${at}`);
  }
  const check = async () => {
    const plus = await boxOf(page.getByRole('button', { name: 'Create a new request' }).first());
    const tops = await page
      .locator('[data-tab-list]')
      .first()
      .locator('[data-tab]')
      .evaluateAll((tabs) => tabs.map((tab) => tab.getBoundingClientRect().top));
    const middles = tops.map((top) => top + 12 - (plus.y + plus.height / 2));
    expect(Math.min(...middles.map(Math.abs))).toBeLessThanOrEqual(1);
  };
  await check();
  await page.getByRole('tab', { selected: true }).first().click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Split right' }).click();
  await page.getByRole('button', { name: 'Layout', exact: true }).click();
  await page.getByRole('menuitem', { name: 'Swap sidebars' }).click();
  await check();
  const sideways = await page
    .locator('[data-tabset]')
    .evaluateAll(
      (panes) =>
        panes.filter(({ parentElement: pane }) => pane && pane.scrollWidth > pane.clientWidth)
          .length,
    );
  expect(sideways).toBe(0);
});
