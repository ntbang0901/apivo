import type { Locator, Page } from '@playwright/test';
import { blankCollection, blankRequest } from '../../src/state/blank';
import { exampleOf } from '../examples';
import { expect, type TestWorkspace, test } from './app';

const WIDTHS = [1800, 1536, 1440, 1280, 1180, 1100, 1000, 960, 880, 760, 640];
/** Hẹp hơn thế này thì khung response chỉ có khi mở thêm khung phải, do ca bày cửa sổ đo. */
const NARROWEST = 260;

/** Request có mọi thứ làm hàng đầu chật: mã dài, cookie, test hỏng, mốc so đã khác. */
async function crowded({ add }: TestWorkspace, server: string) {
  const collection = await add({ kind: 'collection', ...blankCollection('Kho sách 📚') });
  const request = blankRequest({
    name: 'Một request có cái tên rất dài để tab và tiêu đề đều phải cắt bớt',
    url: `${server}/error`,
    scripts: {
      beforeRequest: '',
      afterResponse:
        "pm.test('Trả về 200', () => pm.response.to.have.status(200));\npm.test('Có lời nhắn', () => {});",
    },
    examples: [exampleOf('mốc', { baseline: true })],
  });
  await add({ kind: 'request', ...request }, { parent: collection });
}

/** Những điều phải đúng ở mọi bề ngang. */
const problemsOf = (half: Locator) =>
  half.evaluate((pane) => {
    const found: string[] = [];
    const edge = pane.getBoundingClientRect();
    const shown = (one: Element) =>
      one.checkVisibility({ visibilityProperty: true }) && one.getBoundingClientRect().width > 1;
    const named = (one: Element) =>
      one.getAttribute('aria-label') || one.textContent?.trim() || one.tagName;
    for (const row of pane.querySelectorAll<HTMLElement>('[data-response-row]')) {
      const name = row.dataset.responseRow;
      if (!shown(row)) continue;
      if (row.scrollWidth > row.clientWidth + 1)
        found.push(`hàng ${name} tràn ${row.scrollWidth}/${row.clientWidth}`);
      const controls = [...row.querySelectorAll('button')].filter(shown);
      const boxes = controls.map((one) => ({ one, box: one.getBoundingClientRect() }));
      for (const [index, { one, box }] of boxes.entries()) {
        if (box.left < edge.left - 0.5 || box.right > edge.right + 0.5)
          found.push(`${name}: ${named(one)} thò ra ngoài khung`);
        for (const { one: other, box: next } of boxes.slice(index + 1)) {
          const across = Math.min(box.right, next.right) - Math.max(box.left, next.left);
          const down = Math.min(box.bottom, next.bottom) - Math.max(box.top, next.top);
          if (across > 0.5 && down > 0.5) found.push(`${name}: ${named(one)} đè ${named(other)}`);
        }
        const style = getComputedStyle(one);
        const isCut = one.scrollWidth > one.clientWidth + 1 && style.overflow !== 'visible';
        if (isCut && style.textOverflow !== 'ellipsis') found.push(`${name}: ${named(one)} bị cắt`);
      }
    }
    if (document.documentElement.scrollWidth > window.innerWidth) found.push('trang cuộn ngang');
    return found;
  });

const sections = async (page: Page, half: Locator, check: (section: string) => Promise<void>) => {
  const list = half.getByRole('tablist').first();
  for (const name of [/^Headers/, /^Cookies/, /^(Kết quả test|Test results)/, /^Body/]) {
    if (await list.isVisible()) await list.getByRole('tab', { name }).click();
    else {
      await half.getByRole('button', { name: /^(Mục của response|Response section):/ }).click();
      await page.getByRole('menuitem', { name }).click();
    }
    await check(name.source);
  }
};

async function sweep(page: Page, label: string, halves: () => Locator) {
  const failures: string[] = [];
  for (const width of WIDTHS) {
    await page.setViewportSize({ width, height: 800 });
    const half = halves();
    if (!(await half.isVisible())) continue;
    const size = await half.boundingBox();
    if (!size || size.width < NARROWEST) continue;
    await sections(page, half, async (section) => {
      for (const one of await problemsOf(half))
        failures.push(`${label} ${width} ${section}: ${one}`);
    });
    // Mã trạng thái không bao giờ bị bớt.
    await expect(half.getByRole('button', { name: /^500/ })).toBeVisible();
  }
  return failures;
}

/** Kéo vạch chia tới sát một mép rồi đo khung thật, không chỉ đọc biến. */
async function dragTo(page: Page, half: Locator, x: number, y: number) {
  const bar = page.getByRole('separator', { name: /request.*response/i });
  const box = await bar.filter({ visible: true }).boundingBox();
  if (!box) throw new Error('không thấy vạch chia');
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await page.mouse.down();
  await page.mouse.move(x, y, { steps: 8 });
  await page.mouse.up();
  return (await half.boundingBox()) ?? { width: 0, height: 0 };
}

for (const language of ['en', 'vi'] as const) {
  test.describe(language, () => {
    test.use({ language });

    test(`hàng đầu và hàng hai của response vừa ở mọi bề ngang, nằm dưới và nằm bên phải`, async ({
      openApp,
      workspace,
      server,
      bridge,
    }) => {
      test.setTimeout(120_000);
      await crowded(workspace, server.url);
      const page = await openApp();
      await page.getByRole('treeitem', { name: /Kho sách/ }).click();
      await page.getByRole('treeitem', { name: /Một request/ }).dblclick();
      await page.keyboard.press('Meta+Enter');
      await expect(page.getByRole('button', { name: /^500/ })).toBeVisible();
      const half = () => page.locator('[data-half="response"]').filter({ visible: true }).first();

      const failures = await sweep(page, 'dưới', half);
      await page.setViewportSize({ width: 1440, height: 800 });
      const tall = await dragTo(page, half(), 800, 0);
      failures.push(...(await problemsOf(half())));
      const short = await dragTo(page, half(), 800, 799);
      failures.push(...(await problemsOf(half())));
      expect(tall.height).toBeGreaterThan(short.height + 200);
      await bridge.call('settings.change', { change: { requestLayout: 'columns' } });
      await page.setViewportSize({ width: 1440, height: 800 });
      await expect.poll(async () => (await half().boundingBox())?.x ?? 0).toBeGreaterThan(600);
      failures.push(...(await sweep(page, 'bên phải', half)));
      await page.setViewportSize({ width: 1440, height: 800 });
      const wide = await dragTo(page, half(), 0, 400);
      failures.push(...(await problemsOf(half())));
      const narrow = await dragTo(page, half(), 1439, 400);
      failures.push(...(await problemsOf(half())));
      expect(wide.width).toBeGreaterThan(narrow.width + 200);
      expect(failures).toEqual([]);
    });
  });
}

test('chia đôi khung soạn thì mỗi bên tự gom theo bề ngang của mình', async ({
  openApp,
  workspace,
  server,
}) => {
  test.setTimeout(120_000);
  await crowded(workspace, server.url);
  const page = await openApp();
  await page.getByRole('treeitem', { name: /Kho sách/ }).click();
  await page.getByRole('treeitem', { name: /Một request/ }).dblclick();
  await page.keyboard.press('Meta+Enter');
  await expect(page.getByRole('button', { name: /^500/ })).toBeVisible();
  await page.keyboard.press('Meta+t');
  await page.getByRole('tab', { name: /Một request/ }).click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Tách sang phải' }).click();
  const half = () =>
    page
      .locator('[data-tabset]')
      .filter({ has: page.getByRole('button', { name: /^500/ }) })
      .locator('[data-half="response"]');
  await expect(half()).toBeVisible();
  expect(await sweep(page, 'chia đôi', half)).toEqual([]);
});

/** Những cách bày cửa sổ làm khung response rộng hẹp khác đi, dù cỡ cửa sổ không đổi. */
const ARRANGEMENTS: { name: string; keys: string[] }[] = [
  { name: 'mặc định', keys: [] },
  { name: 'ẩn thanh bên', keys: ['Meta+Backslash'] },
  { name: 'mở khung phải', keys: ['Meta+Shift+Backslash'] },
  { name: 'khung phải, ẩn thanh bên', keys: ['Meta+Shift+Backslash', 'Meta+Backslash'] },
  { name: 'tập trung', keys: ['Meta+Alt+z'] },
];

test('bật tắt khung, chế độ tập trung và đổi chỗ hai bên không làm hàng nào tràn', async ({
  openApp,
  workspace,
  server,
  bridge,
}) => {
  test.setTimeout(180_000);
  await crowded(workspace, server.url);
  const page = await openApp();
  await page.getByRole('treeitem', { name: /Kho sách/ }).click();
  await page.getByRole('treeitem', { name: /Một request/ }).dblclick();
  await page.keyboard.press('Meta+Enter');
  await expect(page.getByRole('button', { name: /^500/ })).toBeVisible();
  const half = page.locator('[data-half="response"]').filter({ visible: true }).first();
  const failures: string[] = [];
  const measured: number[] = [];
  for (const swapped of [false, true]) {
    if (swapped) {
      await page.setViewportSize({ width: 1440, height: 800 });
      await page.keyboard.press('Meta+Shift+P');
      await page.keyboard.insertText('Đổi chỗ hai thanh bên');
      await page.keyboard.press('Enter');
    }
    for (const layout of ['rows', 'columns'] as const) {
      await bridge.call('settings.change', { change: { requestLayout: layout } });
      for (const { name, keys } of ARRANGEMENTS) {
        await page.setViewportSize({ width: 1440, height: 800 });
        for (const key of keys) await page.keyboard.press(key);
        for (const width of [1440, 1100, 880, 640]) {
          await page.setViewportSize({ width, height: 800 });
          const label = `${swapped ? 'đổi chỗ, ' : ''}${layout} ${name} ${width}`;
          if (!(await half.isVisible())) continue;
          measured.push((await half.boundingBox())?.width ?? 0);
          for (const one of await problemsOf(half)) failures.push(`${label}: ${one}`);
          await expect(half.getByRole('button', { name: /^500/ }), label).toBeVisible();
        }
        await page.setViewportSize({ width: 1440, height: 800 });
        for (const key of [...keys].reverse()) await page.keyboard.press(key);
      }
    }
  }
  expect(failures).toEqual([]);
  expect(Math.min(...measured), 'có đo tới khung hẹp nhất').toBeLessThan(230);

  // Nút bị cất vì hẹp vẫn còn trong menu ba chấm.
  await page.keyboard.press('Meta+Shift+Backslash');
  await page.keyboard.press('Meta+Backslash');
  await page.setViewportSize({ width: 880, height: 800 });
  await half.getByRole('button', { name: 'Cách hiện chữ' }).click();
  for (const name of ['Lọc body', 'Tìm trong body', 'Chép body', 'Lưu body thành file…']) {
    const button = half.locator('[data-response-row="body"]').getByRole('button', { name });
    await expect(page.getByRole('menuitem', { name }).or(button).first(), name).toBeAttached();
    const isShown = await button.isVisible();
    await expect(page.getByRole('menuitem', { name }), name).toHaveCount(isShown ? 0 : 1);
  }
  await expect(page.getByRole('menuitem', { name: 'Chép body' })).toBeVisible();
});
