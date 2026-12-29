import { expect, test } from './app';
import { fillSample } from './sample';

test('a new request takes an address at once; send then save into a collection', async ({
  openApp,
  workspace,
  server,
}) => {
  await fillSample(workspace, server.url);
  const page = await openApp();
  await page.getByRole('treeitem', { name: /API cửa hàng/ }).click();

  await page.keyboard.press('Meta+t');
  await expect(page.getByRole('combobox', { name: 'URL' })).toBeFocused();
  await page.keyboard.type(`${server.url}/books?page=2`);
  await page.keyboard.press('Enter');
  await expect(page.getByText('200 OK')).toBeVisible();
  expect(server.received.at(-1)).toMatchObject({ method: 'GET', path: '/books?page=2' });

  await page.keyboard.press('Meta+s');
  const dialog = page.getByRole('dialog', { name: 'Save request' });
  await expect(dialog.getByRole('textbox', { name: 'Name' })).toBeFocused();
  await page.keyboard.type('Sách trang hai');
  await dialog.getByText('API cửa hàng').click();
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(page.getByRole('treeitem', { name: /Sách trang hai/ })).toBeVisible();
});
