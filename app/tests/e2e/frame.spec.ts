import type { Locator, Page } from '@playwright/test';
import { blankCollection, blankRequest } from '../../src/state/blank';
import { expect, openSection, type TestWorkspace, test } from './app';
import { fillSample } from './sample';

const boxOf = async (target: Locator) => {
  const box = await target.boundingBox();
  if (!box) throw new Error(`không thấy ${target}`);
  return box;
};
const middle = async (target: Locator) => {
  const { x, width } = await boxOf(target);
  return x + width / 2;
};
const sidebar = (page: Page) => page.getByTestId('sidebar');
const rail = (page: Page) => page.getByRole('navigation', { name: 'Các mục chính' });

async function set({ call }: TestWorkspace, more: object) {
  const settings = await call('settings.get', {});
  await call('settings.set', { settings: { ...settings, ...more } });
}

test('ô tìm đứng giữa cửa sổ, có nút đèn của macOS hay không cũng vậy', async ({ openApp }) => {
  const page = await openApp();
  const palette = page.locator('[data-tour="palette"]');
  for (const width of [1512, 1100, 900]) {
    await page.setViewportSize({ width, height: 800 });
    for (const lights of [false, true]) {
      await page
        .locator('header[data-tauri-drag-region]')
        .evaluate((bar, on) => bar.toggleAttribute('data-traffic-lights', on), lights);
      const away = Math.abs((await middle(palette)) - width / 2);
      expect(away, `rộng ${width}, nút đèn ${lights}`).toBeLessThanOrEqual(5);
    }
  }
});

test('hàng biểu tượng cách đều và không tràn khi thanh bên hẹp nhất', async ({ openApp }) => {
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

  const line = await boxOf(page.getByRole('separator', { name: 'Cỡ của thanh bên' }));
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

test('mục trống mà thấp thì vẫn đọc được từ dòng đầu, nút cuộn tới được', async ({
  openApp,
  page,
}) => {
  await page.setViewportSize({ width: 1200, height: 640 });
  await openApp();
  for (const name of ['Môi trường', 'Mock', 'Dữ liệu']) await openSection(page, name);
  for (const [id, title, action] of [
    ['mocks', 'Chưa có mock', 'Mock mới…'],
    ['datasets', 'Chưa có dataset', 'Sinh dữ liệu…'],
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

test('ẩn hết các mục thì có lời chỉ cách lấy lại', async ({ openApp }) => {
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
  await expect(sidebar(page).getByText('Mục nào cũng đang ẩn')).toBeVisible();
  await sidebar(page).getByRole('button', { name: 'Hiện lại mọi mục' }).click();
  await expect(sidebar(page).getByRole('button', { name: 'Môi trường' })).toBeVisible();
});

test('phím ở chỗ khác thì dòng đang chọn trong cây nhạt hơn dòng của tab đang mở', async ({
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
  await page.getByRole('combobox', { name: 'Địa chỉ' }).filter({ visible: true }).click();
  await expect(row('Hai')).toHaveAttribute('aria-selected', 'true');
  expect(await ground('Hai')).not.toBe(await ground('Một'));
  await page.getByRole('tree').focus();
  await expect.poll(async () => (await ground('Hai')) === (await ground('Một'))).toBe(true);
});

test('tab xếp nhiều hàng: hàng đang thấy thẳng với các nút, đổi chỗ hai bên vẫn không cuộn ngang', async ({
  openApp,
  workspace,
  server,
}) => {
  await fillSample(workspace, server.url);
  await set(workspace, { previewTabs: false, wrapTabs: true });
  const page = await openApp();
  const address = page.getByRole('combobox', { name: 'Địa chỉ' }).filter({ visible: true });
  for (let at = 0; at < 24; at++) {
    await page.keyboard.press('Meta+t');
    await expect(address).toBeFocused();
    await page.keyboard.insertText(`https://b.example/things/number-${at}`);
  }
  const check = async () => {
    const plus = await boxOf(page.getByRole('button', { name: 'Tạo request mới' }).first());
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
  await page.getByRole('menuitem', { name: 'Tách sang phải' }).click();
  await page.getByRole('button', { name: 'Bố cục', exact: true }).click();
  await page.getByRole('menuitem', { name: 'Đổi chỗ hai thanh bên' }).click();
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
