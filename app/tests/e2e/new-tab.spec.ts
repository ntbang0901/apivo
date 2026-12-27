import { expect, test } from './app';

test('nút cộng tạo request ngay trong khung có nút đó, chuột phải mới ra các loại khác', async ({
  openApp,
}) => {
  const page = await openApp();
  await page.keyboard.press('Meta+t');
  await page.keyboard.type('https://a.test/mot');
  await page.keyboard.press('Meta+t');
  await page.keyboard.type('https://a.test/hai');
  await page.getByRole('tab', { selected: true }).first().click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Tách sang phải' }).click();
  const panes = page.locator('[data-tabset]');
  await expect(panes).toHaveCount(2);
  const left = panes.first();
  const plus = left.getByRole('button', { name: 'Tạo request mới' });
  await plus.click();
  await expect(left.locator('[data-tab]')).toHaveCount(2);
  await expect(panes.last().locator('[data-tab]')).toHaveCount(1);
  await expect(page.getByRole('menu')).toHaveCount(0);
  const address = left.getByRole('combobox', { name: 'Địa chỉ' }).filter({ visible: true });
  await expect(address).toBeFocused();
  await plus.click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'WebSocket' }).click();
  await expect(left.locator('[data-tab]')).toHaveCount(3);
});
