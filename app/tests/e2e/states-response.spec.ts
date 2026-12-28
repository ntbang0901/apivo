import type { Locator, Page } from '@playwright/test';
import { blankCollection, blankRequest } from '../../src/state/blank';
import { expect, type TestWorkspace, test } from './app';

/*
 * Rê thật, bấm giữ thật, đi phím thật trên khung response rồi đọc màu đã tính: mỗi trạng thái đúng
 * biến của theme đang mặc, khác các trạng thái kia, và không đổi cỡ.
 */

const THEMES = ['ember-dark', 'ember-light', 'high-contrast-dark'] as const;

interface Look {
  ground: string;
  ink: string;
  ring: string;
  shadow: string;
  box: string;
}

/** Màu viết kiểu gì (`#hex`, `color-mix`…) cũng quy về bốn số, để so được với nhau. */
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
      ring:
        style.outlineStyle === 'none'
          ? 'không'
          : `${style.outlineWidth} ${rgba(style.outlineColor)}`,
      shadow: style.boxShadow,
      box: [x, y, width, height].map(Math.round).join(' '),
    };
  });

/** Giá trị của một biến theme, hay của một phép trộn từ các biến, quy về bốn số như trên. */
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

const away = (page: Page) => page.mouse.move(2, 2);

async function hovered(page: Page, target: Locator) {
  await target.hover();
  const seen = await look(target);
  await away(page);
  return seen;
}

/** Giữ chuột rồi kéo ra ngoài mới thả, để không thành một cú bấm. */
async function pressed(page: Page, target: Locator) {
  await target.hover();
  await page.mouse.down();
  const seen = await look(target);
  await away(page);
  await page.mouse.up();
  return seen;
}

/** Đi phím thật tới phần tử: đứng ở nó, tiến một bước rồi lùi lại. */
async function tabbed(page: Page, target: Locator) {
  await target.focus();
  await page.keyboard.press('Alt+Tab');
  await page.keyboard.press('Alt+Shift+Tab');
  await expect(target).toBeFocused();
  const seen = await look(target);
  await target.blur();
  // Thẻ hay lời nhắc mở theo phím không được che phần tử đo sau đó.
  await page.keyboard.press('Escape');
  return seen;
}

/** Nền từng trạng thái, `''` là trong suốt. */
type Grounds = { rest: string; hover: string; press: string };

/**
 * Bốn trạng thái của một phần tử: đúng nền, khác nhau từng đôi, không đổi cỡ, chỉ phím mới có vòng.
 * `twins` là cặp trạng thái cố ý giống nhau.
 */
async function check(page: Page, name: string, target: Locator, grounds: Grounds, twins = '') {
  await away(page);
  const states = {
    rest: await look(target),
    hover: await hovered(page, target),
    press: await pressed(page, target),
    key: await tabbed(page, target),
  };
  for (const state of ['rest', 'hover', 'press'] as const) {
    const wanted = grounds[state];
    const want = wanted ? await colorOf(page, wanted) : '0 0 0 0';
    expect
      .soft(states[state].ground, `${name} ${state}: nền phải là ${wanted || 'trong'}`)
      .toBe(want);
    expect.soft(states[state].ring, `${name} ${state}: dùng chuột không có vòng`).toBe('không');
  }
  const focus = await colorOf(page, 'var(--focus)');
  expect.soft(states.key.ring, `${name}: vòng bàn phím`).toBe(`2px ${focus}`);
  const all = Object.entries(states);
  for (const [at, [first, a]] of all.entries()) {
    expect.soft(a.box, `${name} ${first}: đổi cỡ hay xê dịch`).toBe(states.rest.box);
    for (const [second, b] of all.slice(at + 1)) {
      if (twins === `${first} ${second}`) continue;
      const { box: _a, ...one } = a;
      const { box: _b, ...other } = b;
      expect
        .soft(JSON.stringify(one), `${name}: ${first} và ${second} giống hệt nhau`)
        .not.toBe(JSON.stringify(other));
    }
  }
}

async function fill({ add, call }: TestWorkspace, server: string, theme: string) {
  const settings = await call('settings.get', {});
  await call('settings.set', {
    settings: { ...settings, theme: theme.endsWith('sang') ? 'light' : 'dark', fixedTheme: theme },
  });
  const collection = await add({ kind: 'collection', ...blankCollection('Kho') });
  const request = blankRequest({ name: 'Sách', url: `${server}/books` });
  await add({ kind: 'request', ...request }, { parent: collection });
}

const HOVER = 'var(--hover)';
const SELECTED = 'var(--selected)';
const CHOSEN = 'color-mix(in srgb, var(--hover) 67%, var(--surface))';

for (const theme of THEMES) {
  test(`trạng thái của khung response ở ${theme}`, async ({ openApp, workspace, server }) => {
    test.setTimeout(90_000);
    await fill(workspace, server.url, theme);
    const page = await openApp();
    // Màu đổi trong 120 ms, đo giữa chừng là sai.
    await page.emulateMedia({ reducedMotion: 'reduce' });
    await page.getByRole('treeitem', { name: /Kho/ }).click();
    await page.getByRole('treeitem', { name: /Sách/ }).dblclick();
    await page.keyboard.press('Meta+Enter');
    await expect(page.getByRole('button', { name: /^200/ })).toBeVisible();
    const pane = page.locator('[data-half="response"]');
    const tabs = pane.getByRole('tablist', { name: 'Response sections' });
    const button = (name: string | RegExp) => pane.getByRole('button', { name });

    const headers = tabs.getByRole('tab', { name: /Headers/ });
    const body = tabs.getByRole('tab', { name: /Body/ });
    // Bấm giữ một mục là chọn nó ngay, nên đo mục đang chọn trước.
    const chosen = { rest: CHOSEN, hover: SELECTED, press: SELECTED };
    await check(page, 'mục đang chọn', body, chosen, 'hover press');
    await check(page, 'thời gian', button(/ms$/), { rest: '', hover: HOVER, press: SELECTED });
    await check(page, 'dung lượng', button(/KB$/), { rest: '', hover: HOVER, press: SELECTED });

    const status = button(/^200/);
    const rest = await look(status);
    const hover = await hovered(page, status);
    expect.soft(hover.shadow, 'mã trạng thái rê phải có viền').not.toBe(rest.shadow);
    expect.soft(hover.box).toBe(rest.box);
    const key = await tabbed(page, status);
    expect.soft(key.ring).toBe(`2px ${await colorOf(page, 'var(--focus)')}`);

    await check(page, 'viên kiểu', button(/^JSON/), {
      rest: 'var(--button)',
      hover: 'var(--button-hover)',
      press: 'color-mix(in srgb, var(--button) 60%, var(--surface))',
    });
    // Mở bằng chuột thì nhấn giữ đã mở menu.
    await page.keyboard.press('Escape');

    const table = button('Table');
    await check(page, 'nút bảng', table, { rest: '', hover: HOVER, press: SELECTED });
    await table.click();
    await away(page);
    const on = await look(table);
    expect.soft(on.ground, 'bảng đang bật').toBe(await colorOf(page, SELECTED));
    const onHover = await hovered(page, table);
    expect.soft(onHover.ground).toBe(await colorOf(page, 'var(--selected-hover)'));
    expect.soft(onHover.box).toBe(on.box);
    await table.click();

    await check(page, 'mục không chọn', headers, { rest: '', hover: HOVER, press: SELECTED });

    // Bấm chuột vào chữ thì không có vòng, đi phím tới thì có.
    await body.click();
    const text = pane.getByRole('region', { name: 'Response body' });
    const ring = () => text.evaluate((element) => getComputedStyle(element).boxShadow);
    await text.locator('.cm-line').first().click();
    expect.soft(await ring(), 'bấm chuột vào chữ').toBe('none');
    await text.locator('.cm-content').blur();
    await text.locator('.cm-content').focus();
    expect.soft(await ring(), 'phím tới chữ').not.toBe('none');

    await status.click();
    const value = page.getByRole('dialog', { name: 'Status code' }).getByRole('button').first();
    await value.hover();
    expect.soft((await look(value)).ground, 'giá trị in thẻ').toBe(await colorOf(page, HOVER));
  });
}
