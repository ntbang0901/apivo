import { expect, test } from './app';

const BODY = '{\n  "name": "name one",\n  "Name": "two",\n  "list": ["name"]\n}';

test('tìm và thay trong body bằng bàn phím, lọc riêng tên trường, hoàn tác một lần', async ({
  openApp,
}) => {
  const page = await openApp();
  await page.keyboard.press('Meta+t');
  await page.getByRole('tab', { name: 'Body' }).click();
  await page.getByRole('radio', { name: 'raw' }).click();
  const body = page.getByRole('textbox', { name: 'Nội dung body' });
  await body.click();
  await body.fill(BODY);
  await page.keyboard.press('Meta+ArrowUp');

  await page.keyboard.press('Meta+f');
  const find = page.getByRole('search');
  const input = find.getByRole('textbox', { name: 'Tìm', exact: true });
  await expect(input).toBeFocused();
  await page.keyboard.type('name');
  await expect(find.getByRole('status')).toHaveText('1/4');
  await page.keyboard.press('Enter');
  await expect(find.getByRole('status')).toHaveText('2/4');
  await page.keyboard.press('Shift+Enter');
  await expect(find.getByRole('status')).toHaveText('1/4');
  await page.keyboard.press('Meta+Alt+c');
  await expect(find.getByRole('status')).toHaveText('1/3');
  await page.keyboard.press('Meta+Alt+c');

  await page.keyboard.press('Meta+Alt+f');
  await find.getByRole('radio', { name: 'Tên trường' }).click();
  await expect(find.getByRole('status')).toHaveText('1/2');
  await find.getByRole('textbox', { name: 'Thay bằng' }).fill('ten');
  await find.getByRole('button', { name: 'Giữ kiểu hoa thường' }).click();
  await find.getByRole('button', { name: 'Thay tất cả' }).click();
  await expect(find.getByRole('status')).toHaveText('Đã thay 2 chỗ');
  await expect(body).toContainText('"ten": "name one"');
  await expect(body).toContainText('"Ten": "two"');

  await page.keyboard.press('Escape');
  await expect(find).toHaveCount(0);
  await expect(body).toBeFocused();
  await page.keyboard.press('Meta+z');
  await expect(body).toContainText('"name": "name one"');
  await expect(body).toContainText('"Name": "two"');

  // Biểu thức viết sai thì nói vì sao thay vì không tìm gì.
  await page.keyboard.press('Meta+f');
  await input.fill('na(');
  await page.keyboard.press('Meta+Alt+r');
  await expect(find.getByRole('status')).toHaveText('Biểu thức sai');
});
