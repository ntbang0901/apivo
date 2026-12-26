import { expect, test } from './app';

test('bấm đúp vào nút mở hộp thoại thì hộp thoại còn đó, bấm ra nền mới đóng', async ({
  openApp,
}) => {
  const page = await openApp();
  await page.keyboard.press('Meta+Comma');
  await page.getByRole('button', { name: 'Dữ liệu' }).click();
  await page.getByRole('button', { name: 'Xuất cài đặt…' }).dblclick();
  const dialog = page.getByRole('dialog');
  await expect(dialog).toBeVisible();
  await page.waitForTimeout(300);
  await expect(dialog).toBeVisible();
  await page.mouse.click(10, 300);
  await expect(dialog).toHaveCount(0);
});
