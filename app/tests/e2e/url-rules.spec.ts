import { expect, test } from './app';

const TYPED = '/?q=a(b)*c%zz';

test('a collection using legacy URL encoding, while requests outside send the new way', async ({
  openApp,
  workspace,
  server,
}) => {
  const collection = await workspace.add({ kind: 'collection', name: 'API cũ' } as never);
  const request = (name: string) =>
    ({ kind: 'request', name, method: 'GET', url: `${server.url}${TYPED}` }) as never;
  await workspace.add(request('Tìm trong collections'), { parent: collection } as never);
  const other = await workspace.add({ kind: 'collection', name: 'API mới' } as never);
  await workspace.add(request('Tìm bên ngoài'), { parent: other } as never);
  const page = await openApp();

  await page.getByRole('treeitem', { name: /API cũ/ }).dblclick();
  await page.getByRole('tab', { name: /Settings/ }).click();
  await page.getByRole('combobox', { name: 'URL encoding rules' }).click();
  await page.getByRole('option', { name: 'Old, as earlier Postman versions did' }).click();
  await expect(
    page.getByRole('combobox', { name: 'Encode special characters in the URL' }),
  ).toBeDisabled();
  await page.keyboard.press('Meta+s');

  const tree = page.getByRole('tree', { name: 'Collections' });
  await tree.getByRole('treeitem', { name: /API cũ/ }).click();
  await tree.getByRole('treeitem', { name: /Tìm trong collections/ }).click();
  await page.getByRole('button', { name: 'Send', exact: true }).click();
  await expect.poll(() => server.received.at(-1)?.path).toBe('/?q=a%28b%29%2Ac%25zz');

  await tree.getByRole('treeitem', { name: /API mới/ }).click();
  await tree.getByRole('treeitem', { name: /Tìm bên ngoài/ }).click();
  await page.getByRole('button', { name: 'Send', exact: true }).click();
  await expect.poll(() => server.received.length).toBe(2);
  expect(server.received[1]?.path).toBe(TYPED);
});
