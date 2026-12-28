import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import { expect, test } from './app';
import { fillSample } from './sample';

const themes = join(import.meta.dirname, '../../src/styles/themes');
const theme = (id: string) => JSON.parse(readFileSync(join(themes, `${id}.json`), 'utf8'));

const worn = (page: Page) => page.locator('html');
const wears = (page: Page, id: string) => expect(worn(page)).toHaveAttribute('data-theme', id);
/** Biến CSS đang có hiệu lực trên trang. */
const color = (page: Page, name: string) =>
  page.evaluate(
    (name) => getComputedStyle(document.documentElement).getPropertyValue(`--${name}`).trim(),
    name,
  );
const card = (page: Page, name: string) => page.getByRole('radio', { name, exact: true });

async function openThemes(page: Page): Promise<void> {
  await page.keyboard.press('Meta+Comma');
  await page.getByRole('button', { name: 'Theme', exact: true }).click();
  await expect(page.getByRole('heading', { name: 'Theme', exact: true })).toBeVisible();
}

test('rê tới là xem thử cả app, rời ra là về, bấm mới đổi và mở lại vẫn giữ', async ({
  openApp,
}) => {
  const page = await openApp();
  await openThemes(page);
  await wears(page, 'ember-light');
  await page.getByRole('radio', { name: 'Single theme' }).click();

  await card(page, 'Dracula').hover();
  await wears(page, 'dracula');
  expect(await color(page, 'surface')).toBe(theme('dracula').colors.surface);
  await page.getByRole('heading', { name: 'Theme', exact: true }).hover();
  await wears(page, 'ember-light');

  await card(page, 'Nord').click();
  await page.getByRole('heading', { name: 'Theme', exact: true }).hover();
  await wears(page, 'nord');
  await expect(card(page, 'Nord')).toBeChecked();

  await openApp();
  await wears(page, 'nord');
});

test('theo máy thì mỗi bên một theme, máy đổi sáng tối là app đổi ngay', async ({ openApp }) => {
  const page = await openApp();
  await openThemes(page);
  await card(page, 'Alucard').click();
  await card(page, 'Indigo Cloth').click();
  await page.getByRole('heading', { name: 'Theme', exact: true }).hover();
  await wears(page, 'alucard');

  await page.emulateMedia({ colorScheme: 'dark' });
  await wears(page, 'indigo-cloth');
  await expect(
    page.getByText('Your system is in dark mode, so the app is using Indigo Cloth.'),
  ).toBeVisible();
  await page.emulateMedia({ colorScheme: 'light' });
  await wears(page, 'alucard');

  await page.getByRole('radio', { name: 'Single theme' }).click();
  await page.emulateMedia({ colorScheme: 'dark' });
  await wears(page, 'alucard');
});

test('mở lại app không lóe theme khác, kể cả khi phần ruột trả lời chậm', async ({
  openApp,
  bridge,
  page,
}) => {
  await bridge.call('settings.change', { change: { theme: 'dark', fixedTheme: 'dracula' } });
  await openApp();
  await wears(page, 'dracula');

  await page.addInitScript(() => {
    const seen: (string | undefined)[] = [];
    Object.assign(window, { seenThemes: seen });
    new MutationObserver(() => seen.push(document.documentElement.dataset.theme)).observe(
      document,
      { attributes: true, subtree: true, attributeFilter: ['data-theme'] },
    );
  });
  let release = () => {};
  const held = new Promise<void>((done) => {
    release = done;
  });
  await page.route('**/rpc', async (route) => {
    await held;
    await route.continue();
  });
  await page.reload();
  // Phần ruột chưa trả lời gì mà trang đã mặc đúng theme.
  await wears(page, 'dracula');
  await expect(page.locator('body')).toHaveCSS('background-color', 'rgb(33, 34, 44)');
  release();
  await page.getByRole('contentinfo').waitFor();
  const seen = await page.evaluate(
    () => (window as unknown as { seenThemes: string[] }).seenThemes,
  );
  expect(new Set(seen)).toEqual(new Set(['dracula']));
});

test('hai cửa sổ cùng đổi theme', async ({ openApp, bridge, context }) => {
  const page = await openApp();
  const other = await context.newPage();
  await other.goto(bridge.url);
  await other.getByRole('contentinfo').waitFor();

  await openThemes(page);
  await page.getByRole('radio', { name: 'Single theme' }).click();
  await card(page, 'Neon Charcoal').click();
  await wears(other, 'neon-charcoal');
  await page.getByRole('radio', { name: 'Match system' }).click();
  await wears(other, 'ember-light');
});

test('gõ tên theme trong bảng lệnh là thấy ngay, Enter là dùng, Esc là thôi', async ({
  openApp,
  bridge,
}) => {
  const page = await openApp();
  const search = page.getByRole('combobox', {
    name: 'Search requests, environments, commands, settings',
  });

  await page.keyboard.press('Meta+k');
  await search.fill('solarized light');
  await wears(page, 'solarized-light');
  await page.keyboard.press('Escape');
  await wears(page, 'ember-light');

  await page.keyboard.press('Meta+k');
  await search.fill('suong som');
  await page.keyboard.press('Enter');
  await wears(page, 'morning-mist');
  await expect.poll(async () => (await bridge.call('settings.get')).dayTheme).toBe('morning-mist');

  // Theme tối trong lúc máy đang sáng: dùng ngay được, và nói rõ là đã thôi theo máy.
  await page.keyboard.press('Meta+k');
  await search.fill('theme dracula');
  await page.keyboard.press('Enter');
  await wears(page, 'dracula');
  await expect(page.getByText('Using Dracula day and night')).toBeVisible();
  await page.getByRole('button', { name: 'Match system again' }).click();
  await wears(page, 'morning-mist');
});

test('đi hết lưới bằng bàn phím, Enter mới đổi', async ({ openApp }) => {
  const page = await openApp();
  await openThemes(page);
  await page.getByRole('radio', { name: 'Single theme' }).click();
  await card(page, 'Ember Light').focus();
  const names = ['Ember Dark', 'High Contrast Light', 'High Contrast Dark'];
  for (const name of names) {
    await page.keyboard.press('ArrowRight');
    await expect(card(page, name)).toBeFocused();
  }
  await wears(page, 'high-contrast-dark');
  await page.keyboard.press('End');
  await expect(card(page, 'Indigo Cloth')).toBeFocused();
  await page.keyboard.press('Home');
  await page.keyboard.press('ArrowDown');
  await expect(card(page, 'Ember Light')).not.toBeFocused();
  await page.keyboard.press('ArrowUp');
  await expect(card(page, 'Ember Light')).toBeFocused();
  await expect(card(page, 'Ember Light')).toBeChecked();

  await page.keyboard.press('ArrowLeft');
  await page.keyboard.press('Enter');
  await expect(card(page, 'Indigo Cloth')).toBeChecked();
  await page.keyboard.press('Tab');
  await wears(page, 'indigo-cloth');
});

test('màu của workspace thắng theme, rời màu đó ra là về màu của theme', async ({
  openApp,
  workspace,
  server,
  bridge,
}) => {
  await fillSample(workspace, server.url);
  await bridge.call('settings.change', { change: { theme: 'dark', fixedTheme: 'dracula' } });
  const page = await openApp();
  await wears(page, 'dracula');
  const own = theme('dracula').colors['accent-fill'];
  expect(await color(page, 'accent-fill')).toBe(own);

  await workspace.call('workspace.setLook', {
    look: { accent: '#0f7f80', tint: 'soft' },
    shared: false,
  });
  await expect.poll(() => color(page, 'accent-fill')).not.toBe(own);
  await openThemes(page);
  await card(page, 'Ember Dark').click();
  await page.getByRole('heading', { name: 'Theme', exact: true }).hover();
  await wears(page, 'ember-dark');
  expect(await color(page, 'accent-fill')).not.toBe(theme('ember-dark').colors['accent-fill']);
  expect(await color(page, 'accent-fill')).toBe(await color(page, 'accent'));

  await workspace.call('workspace.setLook', { look: null, shared: false });
  await expect
    .poll(() => color(page, 'accent-fill'))
    .toBe(theme('ember-dark').colors['accent-fill']);
});

test('bật tăng tương phản của hệ điều hành thì viền đậm lên theo màu của theme', async ({
  openApp,
  bridge,
}) => {
  await bridge.call('settings.change', { change: { theme: 'light', fixedTheme: 'alucard' } });
  const page = await openApp();
  await wears(page, 'alucard');
  const { colors, moreContrast } = theme('alucard');
  expect(await color(page, 'border')).toBe(colors.border);
  await page.emulateMedia({ contrast: 'more' });
  expect(await color(page, 'border')).toBe(moreContrast.border);
});

test('chọn theme bằng bảng lệnh thì không lóe theme cũ, và con trỏ quay về lưới không đổi theme lại', async ({
  openApp,
}) => {
  const page = await openApp();
  await openThemes(page);
  await page.getByRole('radio', { name: 'Single theme' }).click();
  await card(page, 'Ember Light').focus();
  await page.keyboard.press('ArrowRight');
  await page.keyboard.press('Enter');
  await expect(card(page, 'Ember Dark')).toBeChecked();

  await page.keyboard.press('Meta+k');
  const search = page.getByRole('combobox', {
    name: 'Search requests, environments, commands, settings',
  });
  await expect(search).toBeFocused();
  await search.fill('dracula');
  await wears(page, 'dracula');
  const seen = await page.evaluateHandle(() => {
    const names: (string | undefined)[] = [];
    new MutationObserver(() => names.push(document.documentElement.dataset.theme)).observe(
      document.documentElement,
      { attributes: true, attributeFilter: ['data-theme'] },
    );
    return names;
  });
  await page.keyboard.press('Enter');
  await expect(card(page, 'Dracula')).toBeChecked();
  await expect(card(page, 'Ember Dark')).toBeFocused();
  await wears(page, 'dracula');
  expect((await seen.jsonValue()).filter((name) => name !== 'dracula')).toEqual([]);
});

test('chọn xong bằng phím mà con trỏ còn trên thẻ, máy đổi sáng tối là app vẫn đổi', async ({
  openApp,
}) => {
  const page = await openApp();
  await openThemes(page);
  await card(page, 'Ember Light').focus();
  await page.keyboard.press('ArrowRight');
  await page.keyboard.press('Enter');
  await wears(page, 'high-contrast-light');
  await page.emulateMedia({ colorScheme: 'dark' });
  await wears(page, 'ember-dark');
});

test('tìm trong cài đặt ra đúng phần của theme', async ({ openApp }) => {
  const page = await openApp();
  await page.keyboard.press('Meta+Comma');
  const search = page.getByRole('searchbox', { name: 'Search settings' });
  const found = page.getByRole('region', { name: 'Theme', exact: true });
  const licenses = found.getByRole('button', { name: 'Color sources and licenses' });
  await search.fill('tương phản');
  await expect(card(page, 'High Contrast Dark')).toBeVisible();
  await expect(licenses).toBeHidden();
  await search.fill('giấy phép');
  await expect(licenses).toBeVisible();
  await expect(card(page, 'High Contrast Dark')).toBeHidden();
});

test('chuột nằm yên trên một thẻ thì theme chọn bằng bảng lệnh không bị thẻ đó đè', async ({
  openApp,
}) => {
  const page = await openApp();
  await openThemes(page);
  await page.getByRole('radio', { name: 'Single theme' }).click();
  // Bảng lệnh đang mở thì lưới không còn trong cây trợ năng, nên tìm thẻ bằng CSS.
  const nord = page.locator('[role="radio"][data-theme="nord"]');
  await nord.hover();
  await wears(page, 'nord');
  await nord.evaluate((one) => {
    one.addEventListener('pointerout', () => one.setAttribute('data-mouse', 'away'));
    one.addEventListener('pointerover', () => one.setAttribute('data-mouse', 'back'));
  });
  await page.keyboard.press('Meta+k');
  const search = page.getByRole('combobox', {
    name: 'Search requests, environments, commands, settings',
  });
  await expect(search).toBeFocused();
  await search.fill('theme dracula');
  await expect(nord).toHaveAttribute('data-mouse', 'away');
  await page.keyboard.press('Enter');
  // Bảng lệnh đóng thì trình duyệt tự báo chuột lại nằm trên thẻ, dù không ai động tới chuột.
  await expect(nord).toHaveAttribute('data-mouse', 'back');
  await expect(card(page, 'Dracula')).toBeChecked();
  await wears(page, 'dracula');
});
