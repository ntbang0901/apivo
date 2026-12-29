import type { Page } from '@playwright/test';
import { blankRequest } from '../../src/state/blank';
import { expect, type TestWorkspace, test } from './app';
import { probeLayout } from './layoutProbe';
import { fillSample } from './sample';

const WIDTHS = [640, 700, 760, 840, 880, 940, 1000, 1100, 1200, 1280, 1440, 1600, 1800];

const settle = (page: Page) =>
  page.evaluate(
    () => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done))),
  );

const toggle = (page: Page, name: string) =>
  page.getByRole('contentinfo').getByRole('button', { name, exact: true });

/** Toggles a panel with its status bar button. */
async function show(page: Page, name: string, on: boolean) {
  const button = toggle(page, name);
  if (((await button.getAttribute('aria-pressed')) === 'true') !== on) await button.click();
  await settle(page);
}

async function fill(workspace: TestWorkspace, server: string) {
  const { books } = await fillSample(workspace, server);
  await workspace.add(
    { kind: 'request', ...blankRequest({ name: 'Trống', url: '' }) },
    { parent: books },
  );
}

async function open(
  { call }: TestWorkspace,
  openApp: () => Promise<Page>,
  language: 'vi' | 'en',
  request: RegExp,
): Promise<Page> {
  const settings = await call('settings.get', {});
  await call('settings.set', { settings: { ...settings, language } });
  const page = await openApp();
  await page.getByRole('treeitem', { name: /API cửa hàng/ }).click();
  await page.getByRole('treeitem', { name: /Sách/ }).click();
  await page.getByRole('treeitem', { name: request }).dblclick();
  await expect(page.getByRole('combobox').filter({ visible: true }).first()).toBeVisible();
  return page;
}

/**
 * Opens each request section in turn, checking after each. The whole loop runs in the page, since going back
 * and forth step by step takes minutes.
 */
async function sweep(page: Page, state: string, wrong: Map<string, string>) {
  const found = await page.evaluate(async () => {
    const frame = () =>
      new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)));
    const tabs = () =>
      [...document.querySelectorAll('[role="tablist"]')]
        .find(
          (list) =>
            /Các mục của request|Request sections/.test(list.getAttribute('aria-label') ?? '') &&
            list.checkVisibility(),
        )
        ?.querySelectorAll<HTMLElement>('[role="tab"]') ?? [];
    const probe = (window as unknown as { probeLayout: () => string[] }).probeLayout;
    const all: [string, number][] = [];
    // Sections that do not fit go into the ellipsis button, so count again after each opening.
    for (let at = 0; at === 0 || at < tabs().length; at++) {
      tabs()[at]?.click();
      await frame();
      for (const one of probe()) all.push([one, at]);
    }
    return all;
  });
  for (const [one, at] of found) {
    if (!wrong.has(one)) wrong.set(one, `${state}, mục ${at}`);
  }
}

const SIDEBAR = { vi: 'Sidebar', en: 'Sidebar' };
const PANEL = { vi: 'Panel phải', en: 'Right panel' };

for (const language of ['vi', 'en'] as const) {
  for (const [kind, request] of [
    ['filled', /Thêm sách/],
    ['empty', /Trống/],
  ] as const) {
    test(`every width, ${language}, ${kind} request: nothing overflows, overlaps or is cut off`, async ({
      openApp,
      workspace,
      server,
      page,
    }) => {
      test.setTimeout(120_000);
      await fill(workspace, server.url);
      await page.addInitScript({ content: `window.probeLayout = ${probeLayout.toString()}` });
      await open(workspace, openApp, language, request);
      const wrong = new Map<string, string>();
      for (const width of WIDTHS) {
        await page.setViewportSize({ width, height: 800 });
        await settle(page);
        for (const [side, panel] of [
          [true, true],
          [true, false],
          [false, true],
          [false, false],
        ] as const) {
          await show(page, SIDEBAR[language], side);
          await show(page, PANEL[language], panel);
          await sweep(page, `rộng ${width}, bên ${+side}, phải ${+panel}`, wrong);
        }
      }
      expect([...wrong].map(([what, where]) => `${what} (${where})`)).toEqual([]);
    });
  }
}

const width = (page: Page, id: string) =>
  page.locator(`#${id}`).evaluate((element) => (element as HTMLElement).offsetWidth);
const height = (page: Page, id: string) =>
  page.locator(`[data-half="${id}"]`).evaluate((element) => (element as HTMLElement).offsetHeight);

async function drag(page: Page, label: string, dx: number, dy: number) {
  const line = await page.getByRole('separator', { name: label }).boundingBox();
  if (!line) throw new Error(`no divider ${label}`);
  const [x, y] = [line.x + line.width / 2, line.y + Math.min(line.height / 2, 200)];
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x + dx, y + dy, { steps: 4 });
  await page.mouse.up();
  await settle(page);
}

test('drag dividers fully both ways, arrows, Enter, and a window narrowed then widened', async ({
  openApp,
  workspace,
  server,
}) => {
  await fill(workspace, server.url);
  const page = await open(workspace, openApp, 'en', /Thêm sách/);
  await show(page, 'Right panel', true);

  await drag(page, 'Sidebar size', 1500, 0);
  expect(await width(page, 'sidebar')).toBe(420);
  expect(await width(page, 'center')).toBeGreaterThanOrEqual(439);
  await drag(page, 'Sidebar size', -250, 0);
  expect(await width(page, 'sidebar')).toBe(200);
  await drag(page, 'Right panel size', -1500, 0);
  expect(await width(page, 'side-panel')).toBe(520);
  await drag(page, 'Right panel size', 300, 0);
  expect(await width(page, 'side-panel')).toBe(240);
  expect(await page.evaluate(probeLayout)).toEqual([]);

  const line = page.getByRole('separator', { name: 'Sidebar size' });
  await line.focus();
  await page.keyboard.press('ArrowRight');
  await expect.poll(() => width(page, 'sidebar')).toBe(216);
  await page.keyboard.press('ArrowLeft');
  await expect.poll(() => width(page, 'sidebar')).toBe(200);
  await page.keyboard.press('Enter');
  await expect.poll(() => width(page, 'sidebar')).toBe(279);
  await page.getByRole('separator', { name: 'Right panel size' }).dblclick();
  await expect.poll(() => width(page, 'side-panel')).toBe(340);

  const split = 'Split between request and response';
  await drag(page, split, 0, 900);
  expect(await height(page, 'response')).toBe(120);
  await drag(page, split, 0, -900);
  expect(await height(page, 'request')).toBeGreaterThanOrEqual(264);
  await page.getByRole('separator', { name: split }).focus();
  await page.keyboard.press('Enter');
  await expect.poll(() => height(page, 'response')).toBe(300);

  // Tight, the right panel shrinks then floats; widening returns the chosen size.
  await page.setViewportSize({ width: 940, height: 800 });
  await expect.poll(() => width(page, 'side-panel')).toBe(240);
  await expect.poll(() => width(page, 'sidebar')).toBe(260);
  await page.setViewportSize({ width: 800, height: 800 });
  await expect(page.locator('aside')).toHaveCount(0);
  await toggle(page, 'Right panel').click();
  await expect(page.locator('[data-floating="right"] aside')).toBeVisible();
  await page.keyboard.press('Meta+Shift+\\');
  await expect(page.locator('aside')).toHaveCount(0);
  await toggle(page, 'Right panel').click();
  await page.locator('[data-floating="right"] aside').getByRole('heading', { level: 2 }).click();
  await page.keyboard.press('Escape');
  await expect(page.locator('aside')).toHaveCount(0);
  // With focus still on the button that opened the panel, Esc closes it too.
  await toggle(page, 'Right panel').focus();
  await page.keyboard.press('Enter');
  await expect(page.locator('[data-floating="right"] aside')).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(page.locator('aside')).toHaveCount(0);
  await toggle(page, 'Right panel').click();
  await page.setViewportSize({ width: 1440, height: 800 });
  await expect.poll(() => width(page, 'side-panel')).toBe(340);
  await expect.poll(() => width(page, 'sidebar')).toBe(279);

  // Resizing repeatedly leaves no panel off.
  for (let step = 0; step < 30; step++) {
    await page.setViewportSize({ width: 680 + ((step * 137) % 900), height: 800 });
  }
  await settle(page);
  await expect.poll(() => page.evaluate(probeLayout)).toEqual([]);
});

test('split panes, swapped sides, focus mode, 150% text at an 880 window', async ({
  openApp,
  workspace,
  server,
}) => {
  await fill(workspace, server.url);
  const page = await open(workspace, openApp, 'en', /Thêm sách/);
  await page.getByRole('treeitem', { name: /Danh sách sách/ }).dblclick();
  const check = async (state: string) => {
    await settle(page);
    await expect.poll(() => page.evaluate(probeLayout), { message: state }).toEqual([]);
  };
  await page.getByRole('tab', { selected: true }).first().click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Split right' }).click();
  await show(page, 'Right panel', true);
  for (const size of [1800, 1440, 1100]) {
    await page.setViewportSize({ width: size, height: 800 });
    await check(`chia đôi ${size}`);
  }
  await toggle(page, 'Sidebar').click();
  await toggle(page, 'Sidebar').click();
  await page.getByRole('button', { name: 'Layout', exact: true }).click();
  await page
    .getByRole('menuitemcheckbox', { name: /Swap/ })
    .or(page.getByRole('menuitem', { name: /Swap/ }))
    .click();
  for (const size of [1440, 880]) {
    await page.setViewportSize({ width: size, height: 800 });
    await check(`đổi chỗ ${size}`);
  }
  await page.keyboard.press('Meta+Alt+z');
  await check('tập trung');
  await page.keyboard.press('Meta+Alt+z');
  for (let turn = 0; turn < 5; turn++) await page.keyboard.press('Meta+Equal');
  await page.setViewportSize({ width: 880, height: 640 });
  await check('chữ 150%');
});
