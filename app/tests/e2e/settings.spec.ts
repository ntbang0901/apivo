import { expect, test } from './app';

test('đổi giao diện và ngôn ngữ có tác dụng ngay, mở lại vẫn giữ', async ({ openApp }) => {
  const page = await openApp();
  await page.keyboard.press('Meta+Comma');
  await page.getByRole('radio', { name: 'Tối' }).click();
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark');
  await page.getByRole('radio', { name: 'English' }).click();
  await expect(page.getByRole('heading', { name: 'General' })).toBeVisible();
  await expect(page.locator('html')).toHaveAttribute('lang', 'en');

  await openApp();
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark');
  await expect(page.getByRole('heading', { name: 'General' })).toBeVisible();
});
