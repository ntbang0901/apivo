import { expect, test } from './app';
import { fillSample } from './sample';

test('a draft survives closing its tab, and dragged into a folder becomes a real request', async ({
  openApp,
  workspace,
  server,
}) => {
  const { books } = await fillSample(workspace, server.url);
  const page = await openApp();
  const row = (name: string | RegExp) => page.getByRole('treeitem', { name });
  await expect(row(/Drafts/)).toHaveCount(0);

  await page.keyboard.press('Meta+t');
  await page.getByRole('combobox', { name: 'URL' }).click();
  await page.keyboard.type(`${server.url}/books?q=tho`);
  await expect(row(/Drafts/)).toContainText('1');
  await page.keyboard.press('Meta+w');
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await expect(page.getByRole('tab')).toHaveCount(0);

  // Closing and reopening the app keeps the draft, even with its tab closed.
  await page.waitForTimeout(700);
  await page.reload();
  await row('/books').click();
  await expect(page.getByRole('combobox', { name: 'URL' })).toHaveText(`${server.url}/books?q=tho`);

  await row(/API cửa hàng/).click();
  await row('/books').dragTo(row('Sách'));
  await expect(row(/Drafts/)).toHaveCount(0);
  const saved = async () => {
    const { nodes } = await workspace.call('workspace.tree', {});
    return Object.values(nodes).filter((node) => node?.parent === books && node.name === '/books');
  };
  await expect.poll(async () => (await saved()).length).toBe(1);

  await page.getByRole('button', { name: 'Undo' }).click();
  await expect(row(/Drafts/)).toContainText('1');
  await expect.poll(async () => (await saved()).length).toBe(0);
});

test('a deleted draft can be recovered', async ({ openApp, workspace, server }) => {
  await fillSample(workspace, server.url);
  const page = await openApp();
  await page.keyboard.press('Meta+t');
  await page.getByRole('combobox', { name: 'URL' }).click();
  await page.keyboard.type('https://a.test/xoa-nham');
  const row = page.getByRole('treeitem', { name: '/xoa-nham' });
  await row.click();
  await page.keyboard.press('Meta+Backspace');
  await expect(row).toHaveCount(0);
  await expect(page.getByRole('tab')).toHaveCount(0);
  await page.getByRole('tree').press('Meta+z');
  await expect(row).toBeVisible();
  await expect(page.getByRole('combobox', { name: 'URL' })).toHaveText('https://a.test/xoa-nham');
});
test('typing after dragging a draft into a folder then undoing keeps what was typed', async ({
  openApp,
  workspace,
  server,
}) => {
  await fillSample(workspace, server.url);
  const page = await openApp();
  const row = (name: string | RegExp) => page.getByRole('treeitem', { name });
  const address = page.getByRole('combobox', { name: 'URL' });
  await page.keyboard.press('Meta+t');
  await address.click();
  await page.keyboard.type('https://a.test/nhap');
  await row(/API cửa hàng/).click();
  await row('/nhap').dragTo(row('Sách'));
  await expect(row(/Drafts/)).toHaveCount(0);
  await address.click();
  await page.keyboard.press('Meta+ArrowRight');
  await page.keyboard.type('/go-them');
  await page.getByRole('button', { name: 'Undo' }).click();
  await expect(row(/Drafts/)).toContainText('1');
  await expect(address).toHaveText('https://a.test/nhap/go-them');
  // The name is still the suggested one, so it follows the URL as before getting a place in the tree.
  await expect(row('/nhap/go-them')).toBeVisible();
});

test('saving a draft while it is sending moves the response and history to the new request', async ({
  openApp,
  workspace,
  server,
}) => {
  await fillSample(workspace, server.url);
  const page = await openApp();
  await page.keyboard.press('Meta+t');
  await page.getByRole('combobox', { name: 'URL' }).click();
  await page.keyboard.type(`${server.url}/slow?ms=2500`);
  await page.keyboard.press('Meta+Enter');
  await expect.poll(() => server.received.length).toBe(1);

  await page.keyboard.press('Meta+s');
  const dialog = page.getByRole('dialog', { name: 'Save request' });
  await expect(dialog.getByRole('textbox', { name: 'Name' })).toBeFocused();
  await page.keyboard.type('Chậm');
  await dialog.getByText('API cửa hàng').click();
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(dialog).toHaveCount(0);
  // The tab now shows another item, yet typing goes on where it was.
  await expect(page.getByRole('tab', { name: /Chậm/ })).toBeVisible();
  await expect(page.getByRole('combobox', { name: 'URL' })).toBeFocused();

  await expect(page.getByText('200 OK').filter({ visible: true })).toBeVisible();
  const { nodes } = await workspace.call('workspace.tree', {});
  const saved = Object.values(nodes).find((node) => node?.name === 'Chậm');
  await expect
    .poll(async () => (await workspace.call('history.list', { item: saved?.id })).length)
    .toBe(1);
});
