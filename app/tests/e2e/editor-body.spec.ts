import { expect, test } from './app';

test('gõ JSON: tự đóng, báo sai khi đã rời chỗ gõ, sửa một chạm, làm đẹp, hoàn tác sau khi đổi mục', async ({
  openApp,
  server,
}) => {
  const page = await openApp();
  await page.keyboard.press('Meta+t');
  await page.keyboard.type(`${server.url}/echo`);
  await page.getByRole('button', { name: /^Method/ }).click();
  await page.getByRole('menuitemradio', { name: 'POST' }).click();
  const sections = page.getByRole('tablist', { name: 'Các mục của request' });
  await sections.getByRole('tab', { name: 'Body' }).click();
  await page.getByRole('radio', { name: 'raw' }).click();
  const body = page.getByRole('textbox', { name: 'Nội dung body' });
  const lines = body.locator('.cm-line');
  await expect(page.getByRole('button', { name: 'Làm đẹp' })).toBeDisabled();

  await body.click();
  // Ngoặc và nháy tự đóng, Enter giữa hai ngoặc mở khối.
  await page.keyboard.type('{');
  await page.keyboard.press('Enter');
  await page.keyboard.type('"a": 1');
  await page.keyboard.press('Enter');
  await page.keyboard.type('"b": "bưởi');
  await expect(lines).toHaveText(['{', '  "a": 1', '  "b": "bưởi"', '}']);
  // Con trỏ vẫn ở dòng đang gõ thì dòng trên thiếu dấu phẩy được báo, vì đã rời dòng đó.
  await expect(page.getByText('Dòng 2: Thiếu dấu phẩy')).toBeVisible();
  await page.getByRole('button', { name: 'Sửa hộ' }).click();
  await expect(lines.nth(1)).toHaveText('  "a": 1,');
  await expect(page.getByText(/Dòng 2:/)).toHaveCount(0);

  // Mod+Enter là gửi, không chèn dòng.
  const before = server.received.length;
  await body.click();
  await page.keyboard.press('Meta+Enter');
  await expect.poll(() => server.received.length).toBe(before + 1);
  await expect(lines).toHaveCount(4);

  await body.fill('{"a":1,"b":{{n}}}');
  await page.getByRole('button', { name: 'Làm đẹp' }).click();
  await expect(lines).toHaveCount(4);
  await sections.getByRole('tab', { name: 'Params' }).click();
  await sections.getByRole('tab', { name: 'Body' }).click();
  await body.click();
  await page.keyboard.press('Meta+z');
  await expect(lines).toHaveText(['{"a":1,"b":{{n}}}']);
});
