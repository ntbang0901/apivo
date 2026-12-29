import type { Page } from '@playwright/test';
import { blankBody, blankCollection, blankField, blankRequest } from '../../src/state/blank';
import { expect, type TestWorkspace, test } from './app';

const WIDTHS = [640, 720, 880, 960, 1080, 1200, 1320, 1440, 1600, 1800];
const LONG = 'một-tên-rất-dài-không-có-khoảng-trắng-'.repeat(4);

async function fill({ add }: TestWorkspace) {
  const shop = await add({
    kind: 'collection',
    ...blankCollection('Cart'),
    variables: [
      { name: 'host', value: 'https://a.example', description: '', secret: false, enabled: true },
    ],
  });
  await add(
    {
      kind: 'request',
      ...blankRequest({
        name: `Full ${LONG}`,
        method: 'POST',
        url: `https://a.example/api/${LONG}/:cartId`,
        params: [blankField({ name: LONG, value: LONG, description: LONG })],
        pathParams: [blankField({ name: 'cartId', value: '' })],
        headers: [blankField({ name: 'X Sai tên', value: `${LONG} 🍊` })],
        body: { ...blankBody(), type: 'form', form: [blankField({ name: 'a', value: 'x\ny' })] },
      }),
    },
    { parent: shop },
  );
}

/** Faults in the editor shown: overflow, overlap, cut off text. */
const wrongIn = (page: Page) =>
  page.evaluate(() => {
    const shown = [...document.querySelectorAll<HTMLElement>('[data-item-editor]')].filter(
      (one) => one.offsetWidth > 0,
    );
    if (!shown.length) return ['không thấy khung soạn'];
    const inside = (root: HTMLElement) => {
      const bounds = root.getBoundingClientRect();
      const name = (el: Element) =>
        `${el.tagName.toLowerCase()} "${(el.getAttribute('aria-label') ?? el.textContent ?? '').trim().slice(0, 30)}"`;
      const scrolls = (el: Element) => {
        for (let at = el.parentElement; at && at !== root; at = at.parentElement) {
          if (getComputedStyle(at).overflowX !== 'visible') return true;
        }
        return false;
      };
      /** The really visible part: what has scrolled away may sit under another box. */
      const visible = (el: Element) => {
        let { left, right, top, bottom } = el.getBoundingClientRect();
        for (let at = el.parentElement; at && at !== root; at = at.parentElement) {
          if (getComputedStyle(at).overflow === 'visible') continue;
          const box = at.getBoundingClientRect();
          [left, right] = [Math.max(left, box.left), Math.min(right, box.right)];
          [top, bottom] = [Math.max(top, box.top), Math.min(bottom, box.bottom)];
        }
        return { left, right, top, bottom };
      };
      const seen = [...root.querySelectorAll<HTMLElement>('button, input, textarea')].filter(
        (el) => {
          const box = el.getBoundingClientRect();
          const style = getComputedStyle(el);
          return (
            box.width > 1 &&
            box.height > 1 &&
            style.visibility !== 'hidden' &&
            style.opacity !== '0' &&
            !el.closest('.cm-editor, [aria-hidden="true"]')
          );
        },
      );
      const wrong: string[] = [];
      for (const el of seen) {
        const box = el.getBoundingClientRect();
        if (!scrolls(el) && (box.right > bounds.right + 1 || box.left < bounds.left - 1)) {
          wrong.push(`tràn: ${name(el)}`);
        }
        const clipped = el.tagName === 'BUTTON' && el.scrollWidth > el.clientWidth + 1;
        if (clipped && getComputedStyle(el).textOverflow !== 'ellipsis') {
          wrong.push(`cắt chữ: ${name(el)}`);
        }
      }
      for (const [index, one] of seen.entries()) {
        const a = visible(one);
        for (const other of seen.slice(index + 1)) {
          if (one.contains(other) || other.contains(one)) continue;
          const b = visible(other);
          const wide = Math.min(a.right, b.right) - Math.max(a.left, b.left);
          const high = Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top);
          if (wide > 2 && high > 2) wrong.push(`đè nhau: ${name(one)} và ${name(other)}`);
        }
      }
      // A scroll box needing sideways scrolling, or one cutting text without an ellipsis.
      for (const el of root.querySelectorAll<HTMLElement>('*')) {
        const style = getComputedStyle(el);
        if (style.overflowX === 'visible' || el.scrollWidth <= el.clientWidth + 1) continue;
        // Inputs scroll with the cursor, and code editors have their own scroll bars.
        if (el.closest('.cm-editor, [aria-hidden="true"], .sr-only')) continue;
        // The hidden measuring ruler of the section row is wider than the pane on purpose.
        if (el.matches('input, textarea') || el.querySelector(':scope > [aria-hidden="true"]'))
          continue;
        // The divider's hit area is a few points wider than the line, invisible.
        if (el.querySelector(':scope > [role="separator"]')) continue;
        if (style.textOverflow === 'ellipsis' || !el.clientWidth) continue;
        wrong.push(`cuộn ngang: ${name(el)} ${el.scrollWidth}>${el.clientWidth}`);
      }
      if (document.documentElement.scrollWidth > window.innerWidth) wrong.push('trang cuộn ngang');
      return wrong;
    };
    return shown.flatMap(inside);
  });

/** Every section of the row, including those in the "…" button. */
async function eachSection(page: Page, visit: (name: string) => Promise<void>) {
  const bar = page.getByRole('tablist', { name: /Request sections|Các mục của request/ });
  const more = page.getByRole('button', { name: /^(More sections|Mục khác)$/ });
  const all = [
    'Docs|Tài liệu',
    'Params',
    'Authorization',
    'Headers',
    'Body',
    'Scripts|Script',
    'Settings|Cài đặt',
    'Checks',
  ];
  for (const name of all) {
    const tab = bar.getByRole('tab', { name: new RegExp(`^(${name})`) });
    if (await tab.count()) await tab.click();
    else {
      await more.click();
      await page.getByRole('menuitem', { name: new RegExp(`^(${name})`) }).click();
    }
    await expect(tab).toHaveAttribute('aria-selected', 'true');
    await visit(name);
  }
}

for (const language of ['en', 'vi'] as const) {
  test(`the editor never overflows, overlaps or clips text at any width (${language})`, async ({
    openApp,
    workspace,
    bridge,
  }) => {
    test.setTimeout(120_000);
    await fill(workspace);
    const settings = await bridge.call('settings.get', {});
    await bridge.call('settings.set', { settings: { ...settings, language } });
    const page = await openApp();
    await page.getByRole('treeitem', { name: /Cart/ }).click();
    await page.getByRole('treeitem', { name: /Full/ }).dblclick();
    const wrong = new Set<string>();
    const check = async (where: string) => {
      for (const one of await wrongIn(page)) wrong.add(`${one} (${where})`);
    };
    for (const width of WIDTHS) {
      await page.setViewportSize({ width, height: 800 });
      await eachSection(page, (section) => check(`${section}, ${width}`));
    }
    // A blank request, then open the right panel to narrow the editor further.
    await page.setViewportSize({ width: 1440, height: 800 });
    await page.keyboard.press('Meta+t');
    await page.keyboard.press('Meta+Alt+c');
    for (const width of [880, 1200, 1440]) {
      await page.setViewportSize({ width, height: 800 });
      await eachSection(page, (section) => check(`${section}, trống, ${width}`));
    }
    expect([...wrong]).toEqual([]);
  });
}

test('dragging the divider fully both ways leaves both halves enough to use', async ({
  openApp,
  workspace,
}) => {
  await fill(workspace);
  const page = await openApp();
  await page.getByRole('treeitem', { name: /Cart/ }).click();
  await page.getByRole('treeitem', { name: /Full/ }).dblclick();
  const divider = page.getByRole('separator', { name: 'Split between request and response' });
  const height = async (half: string) =>
    (await page.locator(`[data-half="${half}"]`).boundingBox())?.height ?? 0;
  for (const window of [720, 800, 1100]) {
    await page.setViewportSize({ width: 1280, height: window });
    for (const [to, half, least] of [
      [0, 'request', 190],
      [window, 'response', 120],
    ] as const) {
      const box = await divider.boundingBox();
      if (!box) throw new Error('no divider');
      await page.mouse.move(box.x + 200, box.y);
      await page.mouse.down();
      await page.mouse.move(box.x + 200, to, { steps: 10 });
      await page.mouse.up();
      await expect.poll(() => height(half)).toBeGreaterThanOrEqual(least - 1);
      // The response shrinks to exactly the minimum. The request half may leave the response a maximum
      // keeping it more room, so only check the floor.
      if (half === 'response') {
        expect(await height(half), `${half} in a window ${window} tall`).toBeLessThan(least + 8);
      }
    }
  }
});

/** Layouts other than default: response on the right, large text, swapped sides, focus mode. */
const LAYOUTS = [
  {
    name: 'the response on the right',
    settings: { requestLayout: 'columns' },
    widths: [880, 1000, 1280, 1600],
  },
  { name: 'zoom at 150%', settings: { zoom: 150 }, widths: [880, 1280, 1600] },
  { name: 'the sidebars swapped', memory: 'sides swapped', widths: [880, 1200] },
  { name: 'focus mode', memory: 'focus mode', widths: [640, 960] },
] as const;

for (const layout of LAYOUTS) {
  test(`the editor holds together with ${layout.name}`, async ({ openApp, workspace, bridge }) => {
    test.setTimeout(120_000);
    await fill(workspace);
    await bridge.call('settings.change', {
      change: { language: 'en', ...('settings' in layout ? layout.settings : {}) },
    });
    if ('memory' in layout) {
      await bridge.call('state.set', { key: layout.memory, value: true, app: true });
    }
    const page = await openApp();
    // Focus mode hides the tree, so open the request with the command palette.
    await page.keyboard.press('Meta+k');
    await page.keyboard.type('Full');
    await page.keyboard.press('Enter');
    await expect(page.locator('[data-item-editor]').filter({ visible: true })).toBeVisible();
    await page.keyboard.press('Meta+Alt+c');
    const wrong = new Set<string>();
    for (const width of layout.widths) {
      await page.setViewportSize({ width, height: 800 });
      await eachSection(page, async (section) => {
        for (const one of await wrongIn(page)) wrong.add(`${one} (${section}, ${width})`);
      });
    }
    expect([...wrong]).toEqual([]);
  });
}

test('the editor stays sound when split into two tab groups', async ({ openApp, workspace }) => {
  test.setTimeout(120_000);
  await fill(workspace);
  const page = await openApp();
  await page.getByRole('treeitem', { name: /Cart/ }).click();
  await page.getByRole('treeitem', { name: /Full/ }).dblclick();
  await page.keyboard.press('Meta+t');
  await page.getByRole('tab', { name: /Full/ }).click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Split right' }).click();
  await expect(page.locator('[data-item-editor]').filter({ visible: true })).toHaveCount(2);
  const wrong = new Set<string>();
  for (const width of [960, 1200, 1440, 1800]) {
    await page.setViewportSize({ width, height: 800 });
    await page.waitForTimeout(200);
    for (const one of await wrongIn(page)) wrong.add(`${one} (${width})`);
    // The address bar still has room for a few dozen characters, not all taken by the method box.
    for (const url of await page.getByRole('combobox', { name: 'URL' }).all()) {
      const size = (await url.boundingBox())?.width ?? 0;
      if (size < 90) wrong.add(`ô địa chỉ còn ${Math.round(size)} (${width})`);
    }
  }
  expect([...wrong]).toEqual([]);
});
