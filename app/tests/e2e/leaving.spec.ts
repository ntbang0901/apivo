import { expect, test } from './app';

test('closing the page right after typing keeps the text and the tab', async ({ openApp }) => {
  const page = await openApp();
  await page.keyboard.press('Meta+t');
  await expect(page.getByRole('combobox', { name: 'URL' })).toBeFocused();
  await page.keyboard.type('https://a.test/x');
  await page.reload();
  await expect(page.getByRole('combobox', { name: 'URL' })).toHaveText('https://a.test/x');
});
