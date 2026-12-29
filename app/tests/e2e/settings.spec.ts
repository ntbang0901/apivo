import { join } from 'node:path';
import { expect, test } from './app';
import { fillSample } from './sample';

test('changing appearance and language takes effect at once and survives reopening', async ({
  openApp,
}) => {
  const page = await openApp();
  await page.keyboard.press('Meta+Comma');
  await page.getByRole('button', { name: 'Theme', exact: true }).click();
  await page.getByRole('radio', { name: 'Single theme' }).click();
  await page.getByRole('radio', { name: 'Ember Dark' }).click();
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'ember-dark');
  await page.getByRole('button', { name: 'General', exact: true }).click();
  await page.getByRole('radio', { name: 'English' }).click();
  await expect(page.getByRole('heading', { name: 'General', exact: true })).toBeVisible();
  await expect(page.locator('html')).toHaveAttribute('lang', 'en');

  await openApp();
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'ember-dark');
  await expect(page.getByRole('heading', { name: 'General', exact: true })).toBeVisible();
});

test.describe('a machine in Vietnamese', () => {
  test.use({ language: '', locale: 'vi-VN' });
  test('a freshly installed app still speaks English; choosing Vietnamese switches at once', async ({
    openApp,
  }) => {
    const page = await openApp();
    await expect(page.locator('html')).toHaveAttribute('lang', 'en');
    await page.keyboard.press('Meta+Comma');
    await page.getByRole('radio', { name: 'Tiếng Việt' }).click();
    await expect(page.getByRole('heading', { name: 'Chung', exact: true })).toBeVisible();
  });
});

test('search settings, see changed entries, reset to default', async ({ openApp }) => {
  const page = await openApp();
  await page.keyboard.press('Meta+Comma');
  const search = page.getByRole('searchbox', { name: 'Search settings' });
  await search.fill('quotes');
  await page.getByRole('switch', { name: 'Close quotes automatically' }).click();
  await expect(page.getByRole('region', { name: 'General' })).toBeHidden();
  await expect(page.getByRole('region', { name: 'Editor' })).toBeVisible();
  await page
    .getByRole('button', { name: 'Changed. Reset to default: Close quotes automatically' })
    .click();
  await expect(page.getByRole('switch', { name: 'Close quotes automatically' })).toBeChecked();

  await search.fill('khôngcógìnhưvậy');
  await expect(page.getByText('No matching settings')).toBeVisible();
  await search.press('Escape');
  await expect(page.getByRole('heading', { name: 'General', exact: true })).toBeVisible();
});

test('brackets and quotes auto close separately, previewed at once', async ({ openApp }) => {
  const page = await openApp();
  await page.keyboard.press('Meta+Comma');
  await page.getByRole('button', { name: 'Editor' }).click();
  await page.getByRole('switch', { name: 'Close quotes automatically' }).click();
  const editor = page.getByRole('region', { name: 'Preview' }).getByRole('textbox');
  await editor.click();
  await page.keyboard.press('Meta+a');
  await page.keyboard.type('["');
  await expect(editor).toHaveText('["]');
  await page.getByRole('switch', { name: 'Close quotes automatically' }).click();
  await page.getByRole('switch', { name: 'Close brackets automatically' }).click();
  await editor.click();
  await page.keyboard.press('Meta+a');
  await page.keyboard.type('["');
  await expect(editor).toHaveText('[""');
});

test('take settings to another machine: export to a file, reset, preview then import', async ({
  openApp,
  bridge,
}) => {
  const page = await openApp();
  await page.keyboard.press('Meta+Comma');
  await page.getByRole('button', { name: 'Theme', exact: true }).click();
  await page.getByRole('radio', { name: 'Single theme' }).click();
  await page.getByRole('radio', { name: 'Ember Dark' }).click();
  await page.getByTestId('editor').getByRole('button', { name: 'Data', exact: true }).click();
  await page.getByRole('button', { name: 'Export settings…' }).click();
  const path = join(bridge.folder, 'cài đặt của tôi.json');
  await page.getByRole('textbox', { name: 'Full path' }).fill(path);
  await page.keyboard.press('Enter');
  await expect(page.getByText('Settings exported')).toBeVisible();

  await page.getByRole('button', { name: 'Reset' }).click();
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'ember-light');
  await expect(page.locator('html')).toHaveAttribute('lang', 'en');
  await page.getByRole('button', { name: 'General', exact: true }).click();
  await page.getByRole('radio', { name: 'Tiếng Việt' }).click();
  await page.getByTestId('editor').getByRole('button', { name: 'Dữ liệu' }).click();

  await page.getByRole('button', { name: 'Nhập cài đặt…' }).click();
  await page.getByRole('textbox', { name: 'Đường dẫn đầy đủ' }).fill(path);
  await page.keyboard.press('Enter');
  const review = page.getByRole('dialog', { name: 'Nhập cài đặt' });
  await expect(review.getByRole('listitem')).toHaveText([
    'Cách dùng themeTheo máy sáng tối → thànhMột theme tối',
    'ThemeMặc định → thànhCam Tối',
    'Ngôn ngữTiếng Việt → thànhEnglish',
  ]);
  await review.getByRole('button', { name: 'Nhập', exact: true }).click();
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'ember-dark');
});

test('preset keymaps work at once, and with shortcuts off the mouse still works', async ({
  openApp,
  workspace,
  server,
}) => {
  await fillSample(workspace, server.url);
  const page = await openApp();
  await page.keyboard.press('Meta+Comma');
  await page.getByRole('button', { name: 'Shortcuts' }).click();
  await page.getByRole('combobox', { name: 'Keyboard layout' }).click();
  await page.getByRole('option', { name: 'Like VS Code' }).click();
  const filter = page.getByRole('searchbox', { name: /^Filter by name/ });
  await expect(filter).toBeVisible();
  await page.keyboard.press('Meta+b');
  await expect(filter).toHaveCount(0);
  await page.getByRole('switch', { name: /^Use keyboard shortcuts/ }).click();
  await page.keyboard.press('Meta+b');
  await page.waitForTimeout(300);
  await expect(filter).toHaveCount(0);
  await page.getByRole('button', { name: 'Sidebar', exact: true }).click();
  await expect(filter).toBeVisible();
});

test('narrow window, large text, bottom panel open: every setting is still reachable', async ({
  openApp,
  workspace,
}) => {
  const settings = await workspace.call('settings.get', {});
  await workspace.call('settings.set', { settings: { ...settings, zoom: 150 } });
  const page = await openApp();
  await page.setViewportSize({ width: 880, height: 640 });
  await page.keyboard.press('Meta+j');
  await page.keyboard.press('Meta+Comma');
  const last = page.getByRole('switch', { name: 'Save automatically' });
  await last.scrollIntoViewIfNeeded();
  await expect(last).toBeInViewport({ ratio: 1 });
  await last.click();
  await expect(last).toBeChecked();
});
