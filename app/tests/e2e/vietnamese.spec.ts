import { blankCollection, blankRequest } from '../../src/state/blank';
import { expect, test } from './app';

// Every other spec runs in English. This one holds the Vietnamese interface together.
test.use({ language: 'vi', locale: 'vi-VN' });

test('the interface reads Vietnamese, keeps technical terms and translates engine errors', async ({
  workspace,
  openApp,
  server,
}) => {
  const parent = await workspace.add({ kind: 'collection', ...blankCollection('Cửa hàng') });
  const add = (name: string, url: string) =>
    workspace.add({ kind: 'request', ...blankRequest({ name, url }) }, { parent });
  await add('Danh sách sách', `${server.url}/books`);
  await add('Gọi vào chỗ trống', 'http://127.0.0.1:1/');
  const page = await openApp();

  await page.getByRole('treeitem', { name: /Cửa hàng/ }).click();
  await page.getByRole('treeitem', { name: /Danh sách sách/ }).dblclick();
  await page.getByRole('button', { name: 'Gửi', exact: true }).click();
  await expect(page.getByRole('tab', { name: /^Headers/ }).last()).toBeVisible();
  await expect(page.getByRole('contentinfo')).toContainText('Globals');
  expect(server.received.map(({ path }) => path)).toContain('/books');

  await page.getByRole('treeitem', { name: /Gọi vào chỗ trống/ }).dblclick();
  await page.getByRole('button', { name: 'Gửi', exact: true }).click();
  await expect(page.getByText(/Không kết nối được tới 127\.0\.0\.1:1/)).toBeVisible();
  await expect(page.getByText(/could not connect/i)).toHaveCount(0);
});
