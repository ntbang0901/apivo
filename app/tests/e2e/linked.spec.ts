import { expect, test } from './app';
import { fillSample } from './sample';

test('paste as a link: changes follow the original, and with the original deleted it still sends', async ({
  openApp,
  workspace,
  server,
}) => {
  const { list } = await fillSample(workspace, server.url);
  const page = await openApp();
  const tree = page.getByRole('tree');
  const row = (name: string | RegExp) => tree.getByRole('treeitem', { name });
  const address = page.getByRole('combobox', { name: 'URL' }).filter({ visible: true });
  const send = page.getByRole('button', { name: 'Send', exact: true }).filter({ visible: true });

  await row(/API cửa hàng/).click();
  await row('Sách').click();
  await row('Danh sách sách').click();
  await tree.press('Meta+c');
  await row(/API cửa hàng/).click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Paste as link' }).click();
  await expect(row(/Danh sách sách/)).toHaveCount(2);
  const copy = tree
    .getByRole('treeitem')
    .filter({ has: page.getByLabel('Follows another request') });
  await copy.dblclick();
  await expect(page.getByRole('button', { name: 'Follows “Danh sách sách”' })).toBeVisible();

  // Editing a part following the original asks, and choose to edit the original.
  await address.press('Meta+ArrowRight');
  await page.keyboard.type('&moi=1');
  await page.getByRole('button', { name: 'The original (1 copy)' }).click();
  await expect(page.getByRole('button', { name: '1 copy follows this request' })).toBeVisible();
  await expect(address).toContainText('moi=1');
  await page.keyboard.press('Meta+s');
  await copy.dblclick();
  await expect(address).toContainText('moi=1');
  await send.click();
  await expect.poll(() => server.received.at(-1)?.path).toBe('/books?page=1&size=20&moi=1');

  // Editing separately here leaves the original alone.
  await page
    .getByRole('tab', { name: /^Headers/ })
    .filter({ visible: true })
    .first()
    .click();
  await page.getByRole('button', { name: 'Only here' }).click();
  await expect(page.getByText('Written here, not following “Danh sách sách”')).toBeVisible();
  await page.keyboard.press('Meta+s');

  await tree.focus();
  await row(/^GET Danh sách sách/)
    .first()
    .click();
  await tree.press('Meta+Backspace');
  await expect(page.getByText(/now separate, with all content intact/)).toBeVisible();
  await expect(copy).toHaveCount(0);
  await row(/Danh sách sách/).dblclick();
  await send.click();
  await expect
    .poll(() => server.received.filter(({ path }) => path.includes('moi=1')).length)
    .toBe(2);
  const { nodes } = await workspace.call('workspace.tree', {});
  expect(nodes[list]).toBeUndefined();
});
