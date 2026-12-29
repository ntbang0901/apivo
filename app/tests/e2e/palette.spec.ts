import { expect, test } from './app';
import { fillSample } from './sample';

test('typing without accents finds the right request; send at once or open beside', async ({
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

test('pasting an address creates a request; with no match it searches the whole workspace', async ({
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

test('switch environment and go straight to one setting row', async ({
  openApp,
  workspace,
  server,
}) => {
  await fillSample(workspace, server.url);
  const page = await openApp();

  await page.keyboard.press('Meta+k');
  await page.keyboard.type('@may toi');
  await page.keyboard.press('Enter');
  await page.keyboard.press('Meta+k');
  await page.keyboard.type('@');
  await expect(page.getByRole('option', { name: /Máy tôi/ })).toContainText('In use');

  await page.keyboard.press('Meta+a');
  await page.keyboard.type('vim keys');
  await page.keyboard.press('Enter');
  await expect(page.getByRole('switch', { name: /Use Vim keys/ })).toBeFocused();
});
