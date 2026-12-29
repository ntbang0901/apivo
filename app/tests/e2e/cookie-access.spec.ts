import { blankCollection, blankRequest } from '../../src/state/blank';
import { expect, openTool, test } from './app';

test("a script reading another site's cookie must ask; allowing always stops asking until revoked", async ({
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
  const ask = page.getByRole('dialog', { name: 'Let a script read cookies?' });
  const results = page.getByRole('tab', { name: /^Test results/ }).filter({ visible: true });
  await page.keyboard.press('Meta+Enter');
  await expect(ask).toContainText('read the cookies of 127.0.0.1');
  // An accidental Enter must not allow anything.
  await expect(ask.getByRole('button', { name: 'Deny' })).toBeFocused();
  await page.keyboard.press('Enter');
  await expect(results).toHaveText(/script error/);

  await page.keyboard.press('Meta+Enter');
  await ask.getByRole('button', { name: 'Always allow for this collection' }).click();
  await expect(results).toHaveText(/1\/1/);

  await openTool(page, 'Cookie jar');
  await page.getByText('Scripts that can read cookies without asking (1)').click();
  await page.getByRole('button', { name: /^Revoke access to/ }).click();
  await expect(page.getByText('Scripts that can read cookies without asking (1)')).toHaveCount(0);
  await tree.getByText('Xem đơn').dblclick();
  await page.keyboard.press('Meta+Enter');
  await expect(ask).toBeVisible();
});
