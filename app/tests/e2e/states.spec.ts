import type { Locator, Page } from '@playwright/test';
import { blankCollection, blankRequest } from '../../src/state/blank';
import { expect, type TestWorkspace, test } from './app';

/*
 * Really hovers, presses and tabs, then reads computed colors: each state uses the right variable of the
 * theme, differs from the others and does not change size.
 */

const THEMES = ['ember-dark', 'ember-light', 'high-contrast-dark'] as const;

interface Look {
  ground: string;
  ink: string;
  line: string;
  ring: string;
  shadow: string;
  faint: string;
  box: string;
}

/** Colors however written (`#hex`, `color-mix`, `color(srgb …)`) reduce to four numbers for comparison. */
const look = (target: Locator): Promise<Look> =>
  target.evaluate((element) => {
    const canvas = Object.assign(document.createElement('canvas'), { width: 1, height: 1 });
    const paint = canvas.getContext('2d', { willReadFrequently: true });
    const rgba = (value: string) => {
      if (!paint) return value;
      paint.clearRect(0, 0, 1, 1);
      paint.fillStyle = value;
      paint.fillRect(0, 0, 1, 1);
      return [...paint.getImageData(0, 0, 1, 1).data].join(' ');
    };
    const style = getComputedStyle(element);
    const { x, y, width, height } = element.getBoundingClientRect();
    return {
      ground: rgba(style.backgroundColor),
      ink: rgba(style.color),
      line: rgba(style.borderTopColor),
      ring:
        style.outlineStyle === 'none'
          ? 'không'
          : `${style.outlineWidth} ${style.outlineOffset} ${rgba(style.outlineColor)}`,
      shadow: style.boxShadow,
      faint: style.opacity,
      box: [x, y, width, height].map(Math.round).join(' '),
    };
  });

/** The value of a theme variable, or of a mix of variables, reduced to four numbers as above. */
const colorOf = (page: Page, value: string): Promise<string> =>
  page.evaluate((value) => {
    const probe = document.body.appendChild(document.createElement('div'));
    probe.style.backgroundColor = value;
    const canvas = Object.assign(document.createElement('canvas'), { width: 1, height: 1 });
    const paint = canvas.getContext('2d', { willReadFrequently: true });
    const found = getComputedStyle(probe).backgroundColor;
    probe.remove();
    if (!paint) return found;
    paint.fillStyle = found;
    paint.fillRect(0, 0, 1, 1);
    return [...paint.getImageData(0, 0, 1, 1).data].join(' ');
  }, value);

const token = (name: string) => `var(--${name})`;
const NONE = '0 0 0 0';

async function away(page: Page) {
  await page.mouse.move(2, 300);
}

async function hovered(page: Page, target: Locator): Promise<Look> {
  await target.hover();
  const seen = await look(target);
  await away(page);
  return seen;
}

/** Holds the mouse and drags outside before releasing, so it is not a click. */
async function pressed(page: Page, target: Locator): Promise<Look> {
  await target.hover();
  await page.mouse.down();
  const seen = await look(target);
  await away(page);
  await page.mouse.up();
  return seen;
}

/** Really tabs to the element: stand on it, go one step on and back. */
async function tabbed(page: Page, target: Locator): Promise<Look> {
  await target.focus();
  await page.keyboard.press('Alt+Tab');
  await page.keyboard.press('Alt+Shift+Tab');
  await expect(target).toBeFocused();
  const seen = await look(target);
  await target.blur();
  return seen;
}

/** States must differ pairwise, and none may change size. */
function distinct(name: string, states: Record<string, Look>) {
  const all = Object.entries(states);
  for (const [at, [first, a]] of all.entries()) {
    expect.soft(a.box, `${name} ${first}: resized or moved`).toBe(all[0]?.[1].box);
    for (const [second, b] of all.slice(at + 1)) {
      const { box: _a, ...one } = a;
      const { box: _b, ...other } = b;
      expect
        .soft(JSON.stringify(one), `${name}: ${first} và ${second} giống hệt nhau`)
        .not.toBe(JSON.stringify(other));
    }
  }
}

async function grounds(page: Page, name: string, seen: [Look, string][]) {
  for (const [state, wanted] of seen) {
    const want = wanted === 'none' ? NONE : await colorOf(page, wanted);
    expect.soft(state.ground, `${name}: nền phải là ${wanted}`).toBe(want);
  }
}

async function ringed(page: Page, name: string, state: Look) {
  const focus = await colorOf(page, token('focus'));
  expect.soft(state.ring, `${name}: keyboard ring`).toBe(`2px 1px ${focus}`);
}

async function fill({ add, call }: TestWorkspace, theme: string) {
  const settings = await call('settings.get', {});
  await call('settings.set', {
    settings: {
      ...settings,
      theme: theme.endsWith('sang') ? 'light' : 'dark',
      fixedTheme: theme,
      previewTabs: false,
    },
  });
  const collection = await add({ kind: 'collection', ...blankCollection('Kho') });
  for (const name of ['Một', 'Hai', 'Ba']) {
    await add(
      { kind: 'request', ...blankRequest({ name, url: `/${name}` }) },
      { parent: collection },
    );
  }
}

async function open(page: Page, openApp: () => Promise<Page>) {
  await openApp();
  await page.getByRole('treeitem', { name: /Kho/ }).click();
  await page.getByRole('treeitem', { name: /Một/ }).click();
  await page.getByRole('treeitem', { name: /Hai/ }).click();
  await away(page);
}

for (const theme of THEMES) {
  test.describe(theme, () => {
    test.use({ contextOptions: { reducedMotion: 'reduce' } });

    test('primary, secondary and icon buttons, and buttons on both bars', async ({
      openApp,
      workspace,
      page,
    }) => {
      await fill(workspace, theme);
      await open(page, openApp);
      await expect(page.locator('html')).toHaveAttribute('data-theme', theme);

      const send = page.getByRole('button', { name: 'Send', exact: true });
      const primary = {
        nghỉ: await look(send),
        rê: await hovered(page, send),
        'bấm giữ': await pressed(page, send),
        'bàn phím': await tabbed(page, send),
      };
      distinct('nút Gửi', primary);
      await grounds(page, 'nút Gửi', [
        [primary.nghỉ, token('accent-fill')],
        [primary.rê, token('accent-fill-hover')],
        [primary['bấm giữ'], token('accent-fill-active')],
      ]);
      await ringed(page, 'nút Gửi', primary['bàn phím']);

      const gear = page.getByRole('button', { name: 'Settings', exact: true });
      const icon = {
        nghỉ: await look(gear),
        rê: await hovered(page, gear),
        'bấm giữ': await pressed(page, gear),
        'bàn phím': await tabbed(page, gear),
      };
      distinct('nút icon', icon);
      await grounds(page, 'nút icon', [
        [icon.nghỉ, 'none'],
        [icon.rê, token('hover')],
        [icon['bấm giữ'], token('selected')],
      ]);

      // Open, the icon is filled, while the resting background stays transparent.
      const side = page.getByRole('contentinfo').getByRole('button', { name: 'Sidebar' });
      await expect(side).toHaveAttribute('aria-pressed', 'true');
      const toggle = { nghỉ: await look(side), rê: await hovered(page, side) };
      await grounds(page, 'nút ẩn hiện thanh bên', [
        [toggle.nghỉ, 'none'],
        [toggle.rê, token('selected-hover')],
      ]);

      await page.keyboard.press('Meta+t');
      await away(page);
      const search = page.getByRole('button', { name: 'Search requests, commands, settings' });
      distinct('ô tìm of thanh đầu', {
        nghỉ: await look(search),
        rê: await hovered(page, search),
        'bàn phím': await tabbed(page, search),
      });

      // Clicking with the mouse leaves no ring.
      await gear.click();
      expect.soft((await look(gear)).ring).toBe('không');
    });

    test('tabs, the icon row, section headers and tree rows', async ({
      openApp,
      workspace,
      page,
    }) => {
      await fill(workspace, theme);
      await open(page, openApp);
      const tabs = page.getByRole('tablist').first().getByRole('tab');
      const [other, current] = [tabs.first(), tabs.last()];
      const idle = {
        nghỉ: await look(other),
        rê: await hovered(page, other),
        'đang xem': await look(current),
        'đang xem và rê': await hovered(page, current),
      };
      await grounds(page, 'tab', [
        [idle.nghỉ, 'none'],
        [idle.rê, token('hover')],
        [idle['đang xem'], token('selected')],
        [idle['đang xem và rê'], token('selected-hover')],
      ]);
      expect.soft(idle.rê.box).toBe(idle.nghỉ.box);

      const env = page.getByRole('button', { name: /^Environment:/ });
      const variables = page.getByRole('button', { name: 'Request variables' });
      await grounds(page, 'ô environments', [
        [await hovered(page, env), token('selected')],
        [await hovered(page, variables), token('selected')],
      ]);
      // The two halves have their own rings and Tab stops twice.
      await ringed(page, 'nửa chọn environments', await tabbed(page, env));
      await ringed(page, 'nửa variables', await tabbed(page, variables));

      const rail = page.getByRole('navigation', { name: 'Main sections' });
      const items = rail.getByRole('button', { name: 'Items', exact: true });
      const history = rail.getByRole('button', { name: 'History' });
      const kinds = {
        nghỉ: await look(history),
        rê: await hovered(page, history),
        'bấm giữ': await pressed(page, history),
      };
      distinct('biểu tượng thanh bên', kinds);
      await grounds(page, 'biểu tượng thanh bên', [
        [kinds.rê, token('hover')],
        [kinds['bấm giữ'], token('selected')],
        [await look(items), token('selected')],
        [await hovered(page, items), token('selected-hover')],
      ]);

      const head = page.getByTestId('sidebar').getByRole('button', { name: 'Environments' });
      await ringed(page, 'đầu mục', await tabbed(page, head));

      // Select row A, hover row B, hover A, then move by key: four different looks.
      const row = (name: string) => page.getByRole('treeitem', { name: new RegExp(name) });
      const tree = page.getByRole('tree');
      await row('Một').click();
      await away(page);
      const chosen = {
        'không chọn': await look(row('Ba')),
        rê: await hovered(page, row('Ba')),
        chọn: await look(row('Một')),
        'chọn và rê': await hovered(page, row('Một')),
      };
      await grounds(page, 'line cây', [
        [chosen['không chọn'], 'none'],
        [chosen.rê, token('hover')],
        [chosen.chọn, token('selected')],
        [chosen['chọn và rê'], token('selected-hover')],
      ]);
      await tree.focus();
      await page.keyboard.press('ArrowDown');
      const keyed = await look(row('Hai'));
      const focus = await colorOf(page, token('focus'));
      expect.soft(keyed.ring, 'row with keys: ring around the row').toContain(focus);
      expect
        .soft(keyed.ground, 'row with keys: same background')
        .toBe(await colorOf(page, token('selected')));

      // A button inside a row appears on hover without the name jumping.
      await tree.blur();
      const name = row('Ba').locator('[class*=name]');
      const before = await name.boundingBox();
      await row('Ba').hover();
      await expect(row('Ba').getByRole('button', { name: /More actions/ })).toBeVisible();
      expect.soft(await name.boundingBox()).toEqual(before);
    });

    test('menus, checkboxes, switches, inputs, dividers and home page rows', async ({
      openApp,
      workspace,
      page,
    }) => {
      await fill(workspace, theme);
      await open(page, openApp);

      await page.getByRole('treeitem', { name: /Ba/ }).click({ button: 'right' });
      const menu = page.getByRole('menu');
      const plain = menu.getByRole('menuitem', { name: /^Rename/ });
      const remove = menu.getByRole('menuitem', { name: /^Delete/ });
      const resting = await look(plain);
      await plain.hover();
      const pointed = await look(plain);
      await remove.hover();
      const danger = await look(remove);
      await grounds(page, 'line menu', [
        [resting, 'none'],
        [pointed, token('hover')],
        [danger, token('danger-fill')],
      ]);
      expect.soft(danger.ink).toBe(await colorOf(page, token('on-danger-fill')));
      // Moving by key gives the same color as hovering.
      await away(page);
      await plain.focus();
      await grounds(page, 'line menu đi phím', [[await look(plain), token('hover')]]);
      await page.keyboard.press('Escape');

      const line = page.getByRole('separator', { name: 'Sidebar size' });
      await line.hover({ force: true });
      await grounds(page, 'vạch chia', [[await look(line), token('highlight')]]);
      await away(page);

      await page.keyboard.press('Meta+Comma');
      const settings = page.getByTestId('editor');
      const off = settings.getByRole('switch', { checked: false }).first();
      const on = settings.getByRole('switch', { checked: true }).first();
      const switches = {
        tắt: await look(off),
        'tắt và rê': await hovered(page, off),
        bật: await look(on),
        'bật và rê': await hovered(page, on),
      };
      await grounds(page, 'công tắc', [
        [switches.tắt, token('button')],
        [switches['tắt và rê'], token('button-hover')],
        [switches.bật, token('highlight')],
      ]);
      expect.soft(switches['bật và rê'].ground).not.toBe(switches.bật.ground);
      await ringed(page, 'công tắc', await tabbed(page, off));

      const field = settings.getByRole('searchbox', { name: 'Search settings' });
      const boxed = field.locator('..');
      const rest = await look(boxed);
      await field.click();
      const typing = await look(boxed);
      expect.soft(typing.line, 'field being typed').toBe(await colorOf(page, token('highlight')));
      expect.soft(typing.box, 'field being typed keeps its size').toBe(rest.box);
      expect.soft((await look(field)).ring, 'field being typed has no outer ring').toBe('không');

      await page.keyboard.press('Meta+w');
      await page.getByRole('button', { name: 'Home', exact: true }).click();
      const start = page
        .getByRole('list', { name: 'Pick up where you left off' })
        .getByRole('button')
        .first();
      await away(page);
      const home = {
        nghỉ: await look(start),
        rê: await hovered(page, start),
        'bấm giữ': await pressed(page, start),
        'bàn phím': await tabbed(page, start),
      };
      distinct('line trang chủ', home);
      await grounds(page, 'line trang chủ', [
        [home.rê, token('hover')],
        [home['bấm giữ'], token('selected')],
      ]);

      const make = page.getByRole('button', { name: 'Collection', exact: true });
      const second = {
        nghỉ: await look(make),
        rê: await hovered(page, make),
        'bấm giữ': await pressed(page, make),
        'bàn phím': await tabbed(page, make),
      };
      distinct('nút phụ', second);
      await grounds(page, 'nút phụ', [
        [second.nghỉ, token('button')],
        [second.rê, token('button-hover')],
        [second['bấm giữ'], 'color-mix(in srgb, var(--button) 60%, var(--surface))'],
      ]);
      await ringed(page, 'nút phụ', second['bàn phím']);
    });
  });
}
