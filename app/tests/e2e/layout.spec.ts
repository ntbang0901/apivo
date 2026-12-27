import type { Page } from '@playwright/test';
import { blankCollection, blankRequest } from '../../src/state/blank';
import { expect, test } from './app';
import { fillSample } from './sample';

const box = async (page: Page, selector: string) => {
  const found = await page.locator(selector).first().boundingBox();
  if (!found) throw new Error(`không thấy ${selector}`);
  return found;
};
const response = (page: Page) => page.getByRole('button', { name: 'Gửi + Lưu làm ví dụ' });
const layoutMenu = async (page: Page, item: string) => {
  await page.getByRole('button', { name: 'Bố cục', exact: true }).click();
  await page.getByRole('menuitem', { name: item }).click();
};

async function openList(page: Page) {
  await page.getByRole('treeitem', { name: /API cửa hàng/ }).click();
  await page.getByRole('treeitem', { name: /Đăng nhập/ }).dblclick();
  await expect(response(page)).toBeVisible();
}

test('sắp bố cục, tải lại còn nguyên, đặt lại rồi vẫn hoàn tác được', async ({
  openApp,
  workspace,
  server,
}) => {
  await fillSample(workspace, server.url);
  const page = await openApp();
  await openList(page);
  await layoutMenu(page, 'Bên phải');
  await layoutMenu(page, 'Đổi chỗ hai thanh bên');
  await page.keyboard.press('Meta+j');
  await page.getByRole('navigation', { name: 'Các mục chính' }).click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Môi trường' }).click();

  const check = async () => {
    const request = await box(page, '[data-half="request"]');
    const answer = await box(page, '[data-half="response"]');
    expect(answer.x).toBeGreaterThan(request.x + request.width - 5);
    expect((await box(page, '#sidebar')).x).toBeGreaterThan(answer.x);
    await expect(page.getByRole('region', { name: 'Console' })).toBeVisible();
    await expect(page.getByRole('button', { name: 'Môi trường', exact: true })).toHaveCount(0);
  };
  await check();
  await page.waitForTimeout(500);
  await openApp();
  await check();

  await layoutMenu(page, 'Đặt lại bố cục');
  await expect(page.getByRole('region', { name: 'Console' })).toHaveCount(0);
  await expect(page.getByRole('button', { name: 'Môi trường', exact: true })).toBeVisible();
  const request = await box(page, '[data-half="request"]');
  expect((await box(page, '[data-half="response"]')).y).toBeGreaterThan(
    request.y + request.height - 5,
  );
  expect((await box(page, '#sidebar')).x).toBeLessThan(request.x);

  await page.getByRole('button', { name: 'Hoàn tác' }).click();
  await check();
});

test('phóng to một nửa, gửi thì response tự hiện, tập trung thì chỉ còn khung đang làm', async ({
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
  await expect(page.getByRole('tablist', { name: 'Các mục của response' })).toBeVisible();
  await page.keyboard.press('Meta+Alt+Digit2');
  await expect(page.getByRole('tablist', { name: 'Các mục của request' })).toHaveCount(0);
  await page.getByRole('button', { name: 'Hiện lại phần soạn request' }).click();
  await expect(page.getByRole('tablist', { name: 'Các mục của request' })).toBeVisible();

  await page.keyboard.press('Meta+Alt+z');
  await expect(page.getByRole('tree')).toHaveCount(0);
  await expect(page.getByRole('contentinfo')).toHaveCount(0);
  await expect(page.getByRole('combobox', { name: 'Địa chỉ' })).toBeVisible();
  await page.getByRole('button', { name: 'Thôi tập trung' }).click();
  await expect(page.getByRole('tree')).toBeVisible();
  await page.keyboard.press('Meta+Backslash');
  await expect(page.getByRole('tree')).toHaveCount(0);
  await page.keyboard.press('Meta+Backslash');
  await expect(page.getByRole('tree')).toBeVisible();
});

test('đổi cỡ khung bằng Alt và bánh xe, bấm đúp thì về cỡ đầu', async ({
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
  await page.getByRole('separator', { name: 'Chia chỗ cho request và response' }).dblclick();
  await expect
    .poll(async () => Math.abs((await box(page, '[data-half="response"]')).height - before.height))
    .toBeLessThan(3);

  const width = (await box(page, '#sidebar')).width;
  const edge = page.getByRole('separator', { name: 'Cỡ của thanh bên' });
  await edge.focus();
  await page.keyboard.press('ArrowRight');
  await expect.poll(async () => (await box(page, '#sidebar')).width).toBeGreaterThan(width);
  await edge.dblclick();
  await expect.poll(async () => Math.round((await box(page, '#sidebar')).width)).toBe(279);
});

test('đang gửi mà phóng to phần soạn thì nó vẫn phóng to, không bị trả lại', async ({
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
  await expect(page.getByRole('button', { name: 'Hiện lại response' })).toBeVisible();
  await page.waitForTimeout(300);
  await expect(page.getByRole('button', { name: 'Hiện lại response' })).toBeVisible();
});

test('cửa sổ nhỏ lại rồi rộng ra thì các khung về đúng cỡ người dùng đã kéo', async ({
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
  await drag('Cỡ của thanh bên', 80, 0);
  await drag('Cỡ của khung dưới', 0, -110);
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

  await drag('Cỡ của thanh bên', -300, 0);
  await expect(page.getByRole('tree')).toHaveCount(0);
  await page.keyboard.press('Meta+Backslash');
  await expect.poll(sizes).toEqual(wanted);
});

test('xếp các mục trên thanh mà không cần chuột', async ({ openApp }) => {
  const page = await openApp();
  const rail = page.getByRole('navigation', { name: 'Các mục chính' });
  const names = () =>
    rail.getByRole('button').evaluateAll((all) => all.map((one) => one.getAttribute('aria-label')));
  const before = await names();
  // Tab Mục đứng đầu và không xếp lại được.
  await rail.getByRole('button').nth(1).focus();
  await page.keyboard.press('Shift+F10');
  await page.getByRole('menuitem', { name: 'Đưa ra sau' }).press('Enter');
  await expect.poll(names).toEqual([before[0], before[2], before[1], ...before.slice(3)]);

  await page.getByRole('button', { name: 'Bố cục', exact: true }).click();
  await page.getByRole('menuitem', { name: 'Các mục chính' }).click();
  await page
    .getByRole('menuitemcheckbox', { name: before[1] ?? '' })
    .or(page.getByRole('menuitem', { name: before[1] ?? '' }))
    .click();
  await expect.poll(names).toEqual([before[0], before[2], ...before.slice(3)]);
});

test('cửa sổ hẹp và chữ to: thanh bên thu lại, mở ra thì đè lên, chọn xong thì cất', async ({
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
  await page.getByRole('button', { name: 'Thanh bên', exact: true }).click();
  await page.getByRole('treeitem', { name: /API cửa hàng/ }).click();
  expect((await box(page, '#center')).width).toBeCloseTo(center.width, 0);
  await page.getByRole('treeitem', { name: /Đăng nhập/ }).click();
  await expect(page.getByRole('tree')).toHaveCount(0);
  const address = page.getByRole('combobox', { name: 'Địa chỉ' });
  await expect(address).toBeInViewport({ ratio: 1 });
  await expect(page.getByRole('button', { name: 'Gửi', exact: true })).toBeInViewport({ ratio: 1 });
  await expect(page.getByRole('button', { name: 'Cài đặt', exact: true })).toBeInViewport({
    ratio: 1,
  });

  await page.getByRole('button', { name: 'Thanh bên', exact: true }).click();
  await page.getByRole('tree').focus();
  await page.keyboard.press('Escape');
  await expect(page.getByRole('tree')).toHaveCount(0);
  await page.setViewportSize({ width: 1440, height: 900 });
  await expect(page.getByRole('tree')).toBeVisible();
});

test('cửa sổ hẹp và chữ to: mọi hộp thoại vẫn nằm gọn trong cửa sổ', async ({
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
    // Đo cả cửa sổ bằng cùng một cách, vì mỗi trình duyệt tính số đo khi phóng to một kiểu.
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

test('F6 đi vòng qua các vùng, Esc đưa về phần soạn thảo', async ({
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
  await page.getByRole('combobox', { name: 'Địa chỉ' }).click();
  const seen: (string | null)[] = [];
  for (let step = 0; step < 6; step++) {
    await page.keyboard.press('F6');
    seen.push(await region());
  }
  expect(seen).toEqual(['panels', 'status', 'title', 'rail', 'sidebar', 'editor']);
  await expect(page.getByRole('combobox', { name: 'Địa chỉ' })).toBeFocused();
  await page.keyboard.press('Shift+F6');
  expect(await region()).toBe('sidebar');
  await page.keyboard.press('Escape');
  await expect(page.getByRole('combobox', { name: 'Địa chỉ' })).toBeFocused();
});
