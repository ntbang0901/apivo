import { expect, test } from './app';
import { fillSample } from './sample';

test('gõ không dấu ra đúng request, gửi luôn hoặc mở cạnh bên', async ({
  openApp,
  workspace,
  server,
}) => {
  await fillSample(workspace, server.url);
  const page = await openApp();
  const palette = page.getByRole('combobox', { name: /^Search requests/ });
  const chosen = page.getByRole('option', { selected: true });

  await page.keyboard.press('Meta+k');
  await expect(palette).toBeFocused();
  await page.keyboard.type('ds sach');
  await expect(chosen).toContainText('Danh sách sách');
  await page.keyboard.press('Meta+Enter');
  await expect(page.getByRole('tab', { name: /Danh sách sách/ })).toBeVisible();
  await expect.poll(() => server.received.at(-1)?.path).toBe('/books?page=1&size=20');

  await page.keyboard.press('Meta+k');
  await page.keyboard.type('dang nhap');
  await expect(chosen).toContainText('Đăng nhập');
  await page.keyboard.press('Alt+Enter');
  await expect(page.getByRole('combobox', { name: 'URL' }).filter({ visible: true })).toHaveCount(
    2,
  );

  await page.keyboard.press('Meta+k');
  await page.keyboard.type('/books/42');
  await expect(page.getByRole('option', { name: /books\/:id/ })).toHaveCount(3);
});

test('dán địa chỉ thì tạo request, không khớp gì thì tìm trong cả workspace', async ({
  openApp,
  workspace,
  server,
}) => {
  await fillSample(workspace, server.url);
  const page = await openApp();
  const chosen = page.getByRole('option', { selected: true });

  await page.keyboard.press('Meta+k');
  await page.keyboard.type(`${server.url}/echo?a=1`);
  await expect(chosen).toHaveText(`Create request GET ${server.url}/echo?a=1`);
  await page.keyboard.press('Enter');
  await expect(page.getByRole('combobox', { name: 'URL' })).toContainText('/echo');
  await page.keyboard.press('Meta+Enter');
  await expect.poll(() => server.received.at(-1)?.path).toBe('/echo?a=1');

  await page.keyboard.press('Meta+k');
  await page.keyboard.type('have.status(200)');
  await expect(chosen).toHaveText('Search the whole workspace for “have.status(200)”');
  await page.keyboard.press('Enter');
  await expect(page.getByText('1 match in 1 item')).toBeVisible();
});

test('đổi môi trường và tới thẳng một dòng cài đặt', async ({ openApp, workspace, server }) => {
  await fillSample(workspace, server.url);
  const page = await openApp();

  await page.keyboard.press('Meta+k');
  await page.keyboard.type('@may toi');
  await page.keyboard.press('Enter');
  await page.keyboard.press('Meta+k');
  await page.keyboard.type('@');
  await expect(page.getByRole('option', { name: /Máy tôi/ })).toContainText('In use');

  await page.keyboard.press('Meta+a');
  await page.keyboard.type('phim cua vim');
  await page.keyboard.press('Enter');
  await expect(page.getByRole('switch', { name: /Use Vim keys/ })).toBeFocused();
});
