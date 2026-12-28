import { expect, test } from './app';
import { fillSample } from './sample';

test('nháp còn nguyên sau khi đóng tab, rồi kéo vào folder là thành request thật', async ({
  openApp,
  workspace,
  server,
}) => {
  const { books } = await fillSample(workspace, server.url);
  const page = await openApp();
  const row = (name: string | RegExp) => page.getByRole('treeitem', { name });
  await expect(row(/Nháp/)).toHaveCount(0);

  await page.keyboard.press('Meta+t');
  await page.getByRole('combobox', { name: 'Địa chỉ' }).click();
  await page.keyboard.type(`${server.url}/books?q=tho`);
  await expect(row(/Nháp/)).toContainText('1');
  await page.keyboard.press('Meta+w');
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await expect(page.getByRole('tab')).toHaveCount(0);

  // Tắt rồi mở lại app thì nháp vẫn còn, kể cả khi tab của nó đã đóng.
  await page.waitForTimeout(700);
  await page.reload();
  await row('/books').click();
  await expect(page.getByRole('combobox', { name: 'Địa chỉ' })).toHaveText(
    `${server.url}/books?q=tho`,
  );

  await row(/API cửa hàng/).click();
  await row('/books').dragTo(row('Sách'));
  await expect(row(/Nháp/)).toHaveCount(0);
  const saved = async () => {
    const { nodes } = await workspace.call('workspace.tree', {});
    return Object.values(nodes).filter((node) => node?.parent === books && node.name === '/books');
  };
  await expect.poll(async () => (await saved()).length).toBe(1);

  await page.getByRole('button', { name: 'Hoàn tác' }).click();
  await expect(row(/Nháp/)).toContainText('1');
  await expect.poll(async () => (await saved()).length).toBe(0);
});

test('xóa nháp thì lấy lại được', async ({ openApp, workspace, server }) => {
  await fillSample(workspace, server.url);
  const page = await openApp();
  await page.keyboard.press('Meta+t');
  await page.getByRole('combobox', { name: 'Địa chỉ' }).click();
  await page.keyboard.type('https://a.test/xoa-nham');
  const row = page.getByRole('treeitem', { name: '/xoa-nham' });
  await row.click();
  await page.keyboard.press('Meta+Backspace');
  await expect(row).toHaveCount(0);
  await expect(page.getByRole('tab')).toHaveCount(0);
  await page.getByRole('tree').press('Meta+z');
  await expect(row).toBeVisible();
  await expect(page.getByRole('combobox', { name: 'Địa chỉ' })).toHaveText(
    'https://a.test/xoa-nham',
  );
});
test('gõ thêm sau khi kéo nháp vào folder, rồi hoàn tác thì chữ vừa gõ vẫn còn', async ({
  openApp,
  workspace,
  server,
}) => {
  await fillSample(workspace, server.url);
  const page = await openApp();
  const row = (name: string | RegExp) => page.getByRole('treeitem', { name });
  const address = page.getByRole('combobox', { name: 'Địa chỉ' });
  await page.keyboard.press('Meta+t');
  await address.click();
  await page.keyboard.type('https://a.test/nhap');
  await row(/API cửa hàng/).click();
  await row('/nhap').dragTo(row('Sách'));
  await expect(row(/Nháp/)).toHaveCount(0);
  await address.click();
  await page.keyboard.press('Meta+ArrowRight');
  await page.keyboard.type('/go-them');
  await page.getByRole('button', { name: 'Hoàn tác' }).click();
  await expect(row(/Nháp/)).toContainText('1');
  await expect(address).toHaveText('https://a.test/nhap/go-them');
  // Tên vẫn là tên gợi ý, nên đổi theo URL như trước khi có chỗ trong cây.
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
  await page.getByRole('combobox', { name: 'Địa chỉ' }).click();
  await page.keyboard.type(`${server.url}/slow?ms=2500`);
  await page.keyboard.press('Meta+Enter');
  await expect.poll(() => server.received.length).toBe(1);

  await page.keyboard.press('Meta+s');
  const dialog = page.getByRole('dialog', { name: 'Lưu request' });
  await expect(dialog.getByRole('textbox', { name: 'Tên' })).toBeFocused();
  await page.keyboard.type('Chậm');
  await dialog.getByText('API cửa hàng').click();
  await dialog.getByRole('button', { name: 'Lưu', exact: true }).click();
  await expect(dialog).toHaveCount(0);
  // The tab now shows another item, yet typing goes on where it was.
  await expect(page.getByRole('tab', { name: /Chậm/ })).toBeVisible();
  await expect(page.getByRole('combobox', { name: 'Địa chỉ' })).toBeFocused();

  await expect(page.getByText('200 OK').filter({ visible: true })).toBeVisible();
  const { nodes } = await workspace.call('workspace.tree', {});
  const saved = Object.values(nodes).find((node) => node?.name === 'Chậm');
  await expect
    .poll(async () => (await workspace.call('history.list', { item: saved?.id })).length)
    .toBe(1);
});
