import type { Page } from '@playwright/test';
import { blankCollection, blankRequest } from '../../src/state/blank';
import { expect, test } from './app';
import { fillSample } from './sample';

const box = async (page: Page, selector: string) => {
  const found = await page.locator(selector).first().boundingBox();
  if (!found) throw new Error(`không thấy ${selector}`);
  return found;
};
const response = (page: Page) => page.getByRole('button', { name: 'Send + Save as example' });
const layoutMenu = async (page: Page, item: string) => {
  await page.getByRole('button', { name: 'Layout', exact: true }).click();
  await page.getByRole('menuitem', { name: item, exact: item === 'Right' }).click();
};

async function openList(page: Page) {
  await page.getByRole('treeitem', { name: /API cửa hàng/ }).click();
  await page.getByRole('treeitem', { name: /Đăng nhập/ }).dblclick();
  await expect(response(page)).toBeVisible();
}

test('arrange the layout, still there after reload, and undo even after resetting', async ({
  openApp,
  workspace,
  server,
}) => {
  await fillSample(workspace, server.url);
  const page = await openApp();
  await openList(page);
  await layoutMenu(page, 'Right');
  await layoutMenu(page, 'Swap sidebars');
  await page.keyboard.press('Meta+j');
  await page.getByRole('navigation', { name: 'Main sections' }).click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Environments' }).click();

  const check = async () => {
    const request = await box(page, '[data-half="request"]');
    const answer = await box(page, '[data-half="response"]');
    expect(answer.x).toBeGreaterThan(request.x + request.width - 5);
    expect((await box(page, '#sidebar')).x).toBeGreaterThan(answer.x);
    await expect(page.getByRole('region', { name: 'Console' })).toBeVisible();
    await expect(page.getByRole('button', { name: 'Environments', exact: true })).toHaveCount(0);
  };
  await check();
  await page.waitForTimeout(500);
  await openApp();
  await check();

  await layoutMenu(page, 'Reset layout');
  await expect(page.getByRole('region', { name: 'Console' })).toHaveCount(0);
  await expect(page.getByRole('button', { name: 'Environments', exact: true })).toBeVisible();
  const request = await box(page, '[data-half="request"]');
  expect((await box(page, '[data-half="response"]')).y).toBeGreaterThan(
    request.y + request.height - 5,
  );
  expect((await box(page, '#sidebar')).x).toBeLessThan(request.x);

  await page.getByRole('button', { name: 'Undo' }).click();
  await check();
});

test('maximize one half, sending reveals the response, focus mode leaves only the pane in use', async ({
  openApp,
  workspace,
  server,
}) => {
  await fillSample(workspace, server.url);
  const page = await openApp();
  await openList(page);
  await page.keyboard.press('Meta+Alt+Digit1');
  await expect(response(page)).toHaveCount(0);
  await page.keyboard.press('Meta+Enter');
  await expect(page.getByRole('tablist', { name: 'Response sections' })).toBeVisible();
  await page.keyboard.press('Meta+Alt+Digit2');
  await expect(page.getByRole('tablist', { name: 'Request sections' })).toHaveCount(0);
  await page.getByRole('button', { name: 'Show the request again' }).click();
  await expect(page.getByRole('tablist', { name: 'Request sections' })).toBeVisible();

  await page.keyboard.press('Meta+Alt+z');
  await expect(page.getByRole('tree')).toHaveCount(0);
  await expect(page.getByRole('contentinfo')).toHaveCount(0);
  await expect(page.getByRole('combobox', { name: 'URL' })).toBeVisible();
  await page.getByRole('button', { name: 'Exit focus mode' }).click();
  await expect(page.getByRole('tree')).toBeVisible();
  await page.keyboard.press('Meta+Backslash');
  await expect(page.getByRole('tree')).toHaveCount(0);
  await page.keyboard.press('Meta+Backslash');
  await expect(page.getByRole('tree')).toBeVisible();
});

test('resize panels with Alt and the wheel, double click returns to the initial size', async ({
  openApp,
  workspace,
  server,
}) => {
  await fillSample(workspace, server.url);
  const page = await openApp();
  await openList(page);
  const before = await box(page, '[data-half="response"]');
  await page.mouse.move(before.x + 200, before.y + 200);
  await page.keyboard.down('Alt');
  await page.mouse.wheel(0, -200);
  await page.keyboard.up('Alt');
  await expect
    .poll(async () => (await box(page, '[data-half="response"]')).height)
    .toBeGreaterThan(before.height + 50);
  await page.getByRole('separator', { name: 'Split between request and response' }).dblclick();
  await expect
    .poll(async () => Math.abs((await box(page, '[data-half="response"]')).height - before.height))
    .toBeLessThan(3);

  const width = (await box(page, '#sidebar')).width;
  const edge = page.getByRole('separator', { name: 'Sidebar size' });
  await edge.focus();
  await page.keyboard.press('ArrowRight');
  await expect.poll(async () => (await box(page, '#sidebar')).width).toBeGreaterThan(width);
  await edge.dblclick();
  await expect.poll(async () => Math.round((await box(page, '#sidebar')).width)).toBe(279);
});

test('maximizing the editor while sending keeps it maximized', async ({
  openApp,
  workspace,
  server,
}) => {
  const url = `${server.url}/slow?ms=3000`;
  await workspace
    .add({ kind: 'collection', ...blankCollection('Kho') })
    .then((parent) =>
      workspace.add({ kind: 'request', ...blankRequest({ name: 'Chậm', url }) }, { parent }),
    );
  const page = await openApp();
  await page.getByRole('treeitem', { name: 'Kho' }).click();
  await page.getByRole('treeitem', { name: /Chậm/ }).dblclick();
  await page.keyboard.press('Meta+Enter');
  await expect.poll(() => server.received.length).toBe(1);
  await page.keyboard.press('Meta+Alt+Digit1');
  await expect(page.getByRole('button', { name: 'Show the response again' })).toBeVisible();
  await page.waitForTimeout(300);
  await expect(page.getByRole('button', { name: 'Show the response again' })).toBeVisible();
});

test('shrinking then widening the window returns panels to the sizes the user dragged', async ({
  openApp,
  workspace,
  server,
}) => {
  await fillSample(workspace, server.url);
  const page = await openApp();
  await openList(page);
  await page.keyboard.press('Meta+j');
  const drag = async (name: string, x: number, y: number) => {
    const edge = await page.getByRole('separator', { name }).boundingBox();
    if (!edge) throw new Error(`không thấy ${name}`);
    const from = { x: edge.x + edge.width / 2, y: edge.y + edge.height / 2 };
    await page.mouse.move(from.x, from.y);
    await page.mouse.down();
    await page.mouse.move(from.x + x, from.y + y, { steps: 5 });
    await page.mouse.up();
  };
  await drag('Sidebar size', 80, 0);
  await drag('Bottom panel size', 0, -110);
  const sizes = async () => [
    Math.round((await box(page, '#sidebar')).width),
    Math.round((await box(page, '#drawer')).height),
  ];
  const wanted = await sizes();
  expect(wanted[0]).toBeGreaterThan(330);
  expect(wanted[1]).toBeGreaterThan(330);
  await page.setViewportSize({ width: 700, height: 420 });
  await page.waitForTimeout(500);
  await page.setViewportSize({ width: 1440, height: 900 });
  await expect.poll(sizes).toEqual(wanted);
  await page.waitForTimeout(500);
  await openApp();
  await expect.poll(sizes).toEqual(wanted);

  await drag('Sidebar size', -300, 0);
  await expect(page.getByRole('tree')).toHaveCount(0);
  await page.keyboard.press('Meta+Backslash');
  await expect.poll(sizes).toEqual(wanted);
});

test('reorder bar entries without the mouse', async ({ openApp }) => {
  const page = await openApp();
  const rail = page.getByRole('navigation', { name: 'Main sections' });
  const names = () =>
    rail.getByRole('button').evaluateAll((all) => all.map((one) => one.getAttribute('aria-label')));
  const before = await names();
  // The Items tab comes first and cannot be reordered.
  await rail.getByRole('button').nth(1).focus();
  await page.keyboard.press('Shift+F10');
  await page.getByRole('menuitem', { name: 'Move later' }).press('Enter');
  await expect.poll(names).toEqual([before[0], before[2], before[1], ...before.slice(3)]);

  await page.getByRole('button', { name: 'Layout', exact: true }).click();
  await page.getByRole('menuitem', { name: 'Main sections' }).click();
  await page
    .getByRole('menuitemcheckbox', { name: before[1] ?? '' })
    .or(page.getByRole('menuitem', { name: before[1] ?? '' }))
    .click();
  await expect.poll(names).toEqual([before[0], before[2], ...before.slice(3)]);
});

test('narrow window and large text: the sidebar folds, opening it overlays, choosing puts it away', async ({
  openApp,
  workspace,
  server,
}) => {
  await fillSample(workspace, server.url);
  const settings = await workspace.call('settings.get', {});
  await workspace.call('settings.set', { settings: { ...settings, zoom: 150 } });
  const page = await openApp();
  await page.setViewportSize({ width: 880, height: 640 });
  await expect(page.getByRole('tree')).toHaveCount(0);
  const center = await box(page, '#center');
  await page.getByRole('button', { name: 'Sidebar', exact: true }).click();
  await page.getByRole('treeitem', { name: /API cửa hàng/ }).click();
  expect((await box(page, '#center')).width).toBeCloseTo(center.width, 0);
  await page.getByRole('treeitem', { name: /Đăng nhập/ }).click();
  await expect(page.getByRole('tree')).toHaveCount(0);
  const address = page.getByRole('combobox', { name: 'URL' });
  await expect(address).toBeInViewport({ ratio: 1 });
  await expect(page.getByRole('button', { name: 'Send', exact: true })).toBeInViewport({
    ratio: 1,
  });
  await expect(page.getByRole('button', { name: 'Settings', exact: true })).toBeInViewport({
    ratio: 1,
  });

  await page.getByRole('button', { name: 'Sidebar', exact: true }).click();
  await page.getByRole('tree').focus();
  await page.keyboard.press('Escape');
  await expect(page.getByRole('tree')).toHaveCount(0);
  await page.setViewportSize({ width: 1440, height: 900 });
  await expect(page.getByRole('tree')).toBeVisible();
});

test('narrow window and large text: every dialog stays inside the window', async ({
  openApp,
  workspace,
}) => {
  const settings = await workspace.call('settings.get', {});
  await workspace.call('settings.set', { settings: { ...settings, zoom: 150 } });
  const page = await openApp();
  await page.setViewportSize({ width: 880, height: 640 });
  const shortcuts = {
    'tìm nhanh': 'Meta+k',
    nhập: 'Meta+o',
    'tìm tab': 'Meta+Shift+a',
    'đổi workspace': 'Meta+Shift+o',
  };
  for (const [name, shortcut] of Object.entries(shortcuts)) {
    await page.keyboard.press(shortcut);
    const dialog = page.getByRole('dialog');
    await expect(dialog, name).toBeVisible();
    // Measures the whole window the same way, since browsers compute zoomed metrics differently.
    const outside = await dialog.evaluate((box) => {
      const probe = document.body.appendChild(document.createElement('div'));
      probe.style.cssText = 'position: fixed; inset: 0';
      const [own, all] = [box.getBoundingClientRect(), probe.getBoundingClientRect()];
      probe.remove();
      return {
        left: all.left - own.left,
        right: own.right - all.right,
        top: all.top - own.top,
        bottom: own.bottom - all.bottom,
      };
    });
    expect(Math.max(...Object.values(outside)), `${name}: ${JSON.stringify(outside)}`).toBeLessThan(
      1,
    );
    await page.keyboard.press('Escape');
    await expect(dialog, name).toHaveCount(0);
  }
});

test('F6 cycles through the regions, Esc returns to the editor', async ({
  openApp,
  workspace,
  server,
}) => {
  await fillSample(workspace, server.url);
  const page = await openApp();
  await openList(page);
  const region = () =>
    page.evaluate(() => {
      const found = document.activeElement?.closest('[data-region], [data-tabset]');
      return found?.getAttribute('data-region') ?? (found ? 'editor' : null);
    });
  await page.getByRole('combobox', { name: 'URL' }).click();
  const seen: (string | null)[] = [];
  for (let step = 0; step < 6; step++) {
    await page.keyboard.press('F6');
    seen.push(await region());
  }
  expect(seen).toEqual(['panels', 'status', 'title', 'rail', 'sidebar', 'editor']);
  await expect(page.getByRole('combobox', { name: 'URL' })).toBeFocused();
  await page.keyboard.press('Shift+F6');
  expect(await region()).toBe('sidebar');
  await page.keyboard.press('Escape');
  await expect(page.getByRole('combobox', { name: 'URL' })).toBeFocused();
});
