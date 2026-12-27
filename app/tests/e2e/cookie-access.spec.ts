import { blankCollection, blankRequest } from '../../src/state/blank';
import { expect, test } from './app';

test('script đọc cookie của trang khác phải hỏi, cho luôn thì thôi hỏi tới khi bị thu hồi', async ({
  openApp,
  server,
  workspace,
}) => {
  const parent = await workspace.add({ kind: 'collection', ...blankCollection('Cửa hàng') });
  const add = (name: string, url: string, afterResponse = '') => {
    const doc = blankRequest({ name, url, scripts: { beforeRequest: '', afterResponse } });
    return workspace.add({ kind: 'request', ...doc }, { parent });
  };
  await add('Đăng nhập', `${server.url}/login`);
  const elsewhere = server.url.replace('127.0.0.1', 'localhost');
  const read = `const phien = await pm.cookies.jar().get('${server.url}/', 'session');
pm.test('đọc được', () => pm.expect(phien).to.be.a('string'));`;
  await add('Xem đơn', `${elsewhere}/echo`, read);
  const page = await openApp();
  const tree = page.getByRole('tree');
  await tree.getByText('Cửa hàng').click();
  await page.keyboard.press('ArrowRight');
  await tree.getByText('Đăng nhập').dblclick();
  await page.keyboard.press('Meta+Enter');
  await expect(page.getByText('200 OK')).toBeVisible();

  await tree.getByText('Xem đơn').dblclick();
  await expect(page.getByRole('tab', { name: /Xem đơn/, selected: true })).toBeVisible();
  const ask = page.getByRole('dialog', { name: 'Cho script đọc cookie?' });
  const results = page.getByRole('tab', { name: /^Kết quả test/ }).filter({ visible: true });
  await page.keyboard.press('Meta+Enter');
  await expect(ask).toContainText('đọc cookie của 127.0.0.1');
  // Enter lỡ tay không được cho phép gì.
  await expect(ask.getByRole('button', { name: 'Từ chối' })).toBeFocused();
  await page.keyboard.press('Enter');
  await expect(results).toHaveText(/lỗi script/);

  await page.keyboard.press('Meta+Enter');
  await ask.getByRole('button', { name: 'Luôn cho phép với collection này' }).click();
  await expect(results).toHaveText(/1\/1/);

  await page.getByRole('button', { name: 'Cookie', exact: true }).click();
  await page.getByText('Script được đọc cookie không cần hỏi (1)').click();
  await page.getByRole('button', { name: /^Thu hồi quyền đọc cookie/ }).click();
  await expect(page.getByText('Script được đọc cookie không cần hỏi (1)')).toHaveCount(0);
  await tree.getByText('Xem đơn').dblclick();
  await page.keyboard.press('Meta+Enter');
  await expect(ask).toBeVisible();
});
