import { expect, test } from './app';

const TYPED = '/?q=a(b)*c%zz';

test('collection dùng cách mã hóa URL cũ, request bên ngoài vẫn gửi theo cách mới', async ({
  openApp,
  workspace,
  server,
}) => {
  const collection = await workspace.add({ kind: 'collection', name: 'API cũ' } as never);
  const request = (name: string) =>
    ({ kind: 'request', name, method: 'GET', url: `${server.url}${TYPED}` }) as never;
  await workspace.add(request('Tìm trong collection'), { parent: collection } as never);
  const other = await workspace.add({ kind: 'collection', name: 'API mới' } as never);
  await workspace.add(request('Tìm bên ngoài'), { parent: other } as never);
  const page = await openApp();

  await page.getByRole('treeitem', { name: /API cũ/ }).dblclick();
  await page.getByRole('tab', { name: /Cài đặt/ }).click();
  await page.getByRole('combobox', { name: 'Cách mã hóa URL' }).click();
  await page.getByRole('option', { name: 'Cũ, như các bản Postman trước đây' }).click();
  await expect(
    page.getByRole('combobox', { name: 'Tự mã hóa ký tự đặc biệt trong URL' }),
  ).toBeDisabled();
  await page.keyboard.press('Meta+s');

  const tree = page.getByRole('tree', { name: 'Collections' });
  await tree.getByRole('treeitem', { name: /API cũ/ }).click();
  await tree.getByRole('treeitem', { name: /Tìm trong collection/ }).click();
  await page.getByRole('button', { name: 'Gửi', exact: true }).click();
  await expect.poll(() => server.received.at(-1)?.path).toBe('/?q=a%28b%29%2Ac%25zz');

  await tree.getByRole('treeitem', { name: /API mới/ }).click();
  await tree.getByRole('treeitem', { name: /Tìm bên ngoài/ }).click();
  await page.getByRole('button', { name: 'Gửi', exact: true }).click();
  await expect.poll(() => server.received.length).toBe(2);
  expect(server.received[1]?.path).toBe(TYPED);
});
