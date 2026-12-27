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

test('response dùng cùng ô tìm: chữ đã tìm ở body, lọc tên trường, chọn hết, không có ô thay', async ({
  openApp,
  server,
}) => {
  const page = await openApp();
  await page.keyboard.press('Meta+t');
  const address = page.getByRole('combobox', { name: 'Địa chỉ' });
  await address.fill(`${server.url}/echo`);
  await page.getByRole('button', { name: /^Method/ }).click();
  await page.getByRole('menuitemradio', { name: 'POST' }).click();
  await page.getByRole('tab', { name: 'Body' }).click();
  await page.getByRole('radio', { name: 'raw' }).click();
  const body = page.getByRole('textbox', { name: 'Nội dung body' });
  await body.fill('{"{{sach}}": "sach", "kho": "sach"}');
  await body.click();
  await page.keyboard.press('Meta+f');
  await page.keyboard.type('sach');
  // Chỗ đang đứng nằm trong một `{{biến}}`: chữ vẫn phải đọc được, không bị nền của biến che.
  const inside = body.locator(
    '.cm-searchMatch-selected [data-variable], [data-variable] .cm-searchMatch-selected',
  );
  await expect(inside.first()).toBeVisible();
  const [ink, ground] = await inside.first().evaluate((node) => {
    const style = getComputedStyle(node);
    return [style.color, style.backgroundColor];
  });
  expect(ink).not.toBe(ground);
  expect(ground).toBe(
    await page.evaluate(() => {
      const probe = document.body.appendChild(document.createElement('div'));
      probe.style.backgroundColor = 'var(--warn)';
      return getComputedStyle(probe).backgroundColor;
    }),
  );
  await page.keyboard.press('Escape');
  await page.keyboard.press('Meta+Enter');

  const response = page.getByRole('region', { name: 'Body của response' });
  await expect(response).toContainText('kho');
  await response.locator('.cm-content').click();
  await page.keyboard.press('Meta+f');
  const find = page.getByRole('search', { name: 'Tìm trong body' });
  // Chữ vừa tìm ở request còn đó.
  await expect(find.getByRole('textbox', { name: 'Chữ cần tìm' })).toBeFocused();
  await expect(find.getByRole('textbox', { name: 'Chữ cần tìm' })).toHaveValue('sach');
  const status = find.getByRole('status');
  await expect(status).toHaveText(/^1\/\d+$/);
  const total = Number((await status.textContent())?.split('/')[1]);

  await find.getByRole('button', { name: 'Thêm lựa chọn tìm' }).click();
  await expect(find.getByRole('textbox', { name: 'Thay bằng' })).toHaveCount(0);
  await find.getByRole('radio', { name: 'Tên trường' }).click();
  await expect(status).not.toHaveText(new RegExp(`/${total}$`));
  await find.getByRole('radio', { name: 'Mọi chỗ' }).click();
  await expect(status).toHaveText(new RegExp(`/${total}$`));
  await find.getByRole('button', { name: 'Chọn mọi chỗ' }).click();
  await expect(response.locator('.cm-selectionBackground')).toHaveCount(total);
  await expect(response.locator('.cm-ruler i').first()).toBeAttached();

  await find.getByRole('textbox', { name: 'Chữ cần tìm' }).fill('sa(');
  await find.getByRole('button', { name: 'Biểu thức chính quy' }).click();
  await expect(status).toHaveText('Biểu thức sai');
  await page.keyboard.press('Escape');
  await expect(find).toHaveCount(0);
});
