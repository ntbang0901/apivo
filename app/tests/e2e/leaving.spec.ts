import { expect, test } from './app';

test('gõ xong đóng trang ngay thì chữ và tab vẫn còn', async ({ openApp }) => {
  const page = await openApp();
  await page.keyboard.press('Meta+t');
  await expect(page.getByRole('combobox', { name: 'Địa chỉ' })).toBeFocused();
  await page.keyboard.type('https://a.test/x');
  await page.reload();
  await expect(page.getByRole('combobox', { name: 'Địa chỉ' })).toHaveText('https://a.test/x');
});
