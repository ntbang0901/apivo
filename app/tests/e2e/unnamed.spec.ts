import {
  blankCollection,
  blankEnvironment,
  blankFolder,
  blankRequest,
} from '../../src/state/blank';
import { expect, test } from './app';

test('request và folder tên rỗng thấy được và mở được ở cây, tab, lịch sử', async ({
  openApp,
  workspace,
  server,
}) => {
  const collection = await workspace.add({ kind: 'collection', ...blankCollection('Kho') });
  const folder = await workspace.add(
    { kind: 'folder', ...blankFolder('') },
    { parent: collection },
  );
  await workspace.add(
    { kind: 'request', ...blankRequest({ name: '', url: `${server.url}/books` }) },
    { parent: folder },
  );
  const page = await openApp();
  const tree = page.getByRole('tree');
  await page.getByRole('treeitem', { name: /Kho/ }).click();
  await tree.getByRole('treeitem', { name: /Untitled/ }).click();
  await tree.getByRole('treeitem', { name: /GET.*Chưa đặt tên/ }).dblclick();
  const tab = page.getByRole('tablist', { name: 'Tabs' }).getByRole('tab', {
    name: /Untitled/,
  });
  await expect(tab.last()).toHaveAttribute('aria-selected', 'true');
  const name = page.getByRole('textbox', { name: 'Request name' });
  await expect(name).toHaveValue('');
  await expect(name).toHaveAttribute('placeholder', 'Untitled');
  await page.keyboard.press('Meta+Enter');
  await expect(page.getByText('200 OK', { exact: true }).first()).toBeVisible();

  await page.getByRole('button', { name: 'History', exact: true }).click();
  const sent = page.getByRole('option', { name: /Untitled/ });
  await sent.click();
  await expect(sent).toBeVisible();
  const { doc } = await workspace.call('item.read', { id: folder });
  expect(doc.name).toBe('');
});

test('tên rỗng vẫn đọc được ở khung xác thực, cấu hình chạy, kết quả chạy và chỗ tìm', async ({
  openApp,
  workspace,
  server,
}) => {
  const collection = await workspace.add({
    kind: 'collection',
    ...blankCollection(''),
    auth: { type: 'bearer', token: 'abc' },
  });
  const folder = await workspace.add(
    { kind: 'folder', ...blankFolder('') },
    { parent: collection },
  );
  await workspace.add(
    { kind: 'request', ...blankRequest({ name: '', url: `${server.url}/books` }) },
    { parent: folder },
  );
  const page = await openApp();
  const tree = page.getByRole('tree');
  await tree.getByRole('treeitem').first().click();
  await tree.getByRole('treeitem').nth(1).click();
  await tree.getByRole('treeitem').nth(2).dblclick();
  await page.getByRole('tab', { name: 'Authorization' }).click();
  const from = page.getByRole('paragraph').filter({ hasText: 'đặt ở' }).getByRole('button');
  await expect(from).toHaveText('Untitled');

  await tree.getByRole('treeitem').first().click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Run…' }).click();
  const planned = page.getByRole('listbox', { name: 'Requests to run' }).getByRole('option');
  await expect(planned).toHaveText([/Untitled/, /Untitled/]);
  await page.getByRole('button', { name: 'Run 1 request' }).click();
  const results = page.getByRole('listbox', { name: 'Results by request' }).getByRole('option');
  await expect(results).toHaveText([/Untitled/, /Untitled/]);

  await page.keyboard.press('Meta+Shift+f');
  await page.keyboard.type('books');
  await expect(page.getByTitle('Chưa đặt tên › Chưa đặt tên › Chưa đặt tên')).toBeVisible();
});

test('môi trường tên rỗng vẫn thấy được ở bộ chọn và thanh bên', async ({ openApp, workspace }) => {
  await workspace.add({ kind: 'environment', ...blankEnvironment('') });
  const page = await openApp();
  await page.getByRole('button', { name: /^Environment:/ }).click();
  const choice = page.getByRole('dialog').getByRole('button', { name: 'Untitled', exact: true });
  await choice.click();
  await expect(page.getByRole('button', { name: 'Environment: Untitled' })).toBeVisible();
  await page.getByRole('button', { name: 'Environments', exact: true }).first().click();
  await expect(
    page
      .getByRole('region', { name: 'Environments' })
      .getByRole('button', { name: 'Untitled', exact: true }),
  ).toBeVisible();
});

test('câu hỏi về thứ tên rỗng vẫn nói rõ đó là thứ chưa đặt tên', async ({
  openApp,
  workspace,
  server,
}) => {
  const shop = await workspace.add({ kind: 'collection', ...blankCollection('Kho') });
  await workspace.add(
    { kind: 'request', ...blankRequest({ name: '', method: 'DELETE', url: `${server.url}/echo` }) },
    { parent: shop },
  );
  const real = { careful: true, confirmChanges: true };
  await workspace.add({ kind: 'environment', ...blankEnvironment(''), ...real });
  const page = await openApp();
  await page.getByRole('treeitem', { name: /Kho/ }).click();
  await page.getByRole('treeitem', { name: /Untitled/ }).dblclick();
  await page.getByRole('button', { name: /^Environment:/ }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Untitled', exact: true }).click();
  await page.keyboard.press('Meta+Enter');
  await expect(page.getByRole('dialog', { name: 'Send DELETE in Untitled?' })).toBeVisible();
  await page.keyboard.press('Escape');

  const address = page.getByRole('combobox', { name: 'URL' }).filter({ visible: true });
  await address.press('Meta+ArrowRight');
  await page.keyboard.type('?a=1');
  await page.keyboard.press('Meta+w');
  const leaving = page.getByRole('dialog', { name: 'Save “Untitled” before closing?' });
  await expect(leaving).toBeVisible();
});

test('biến toàn cục mang đúng tên của nó ở trang chủ', async ({ openApp }) => {
  const page = await openApp();
  await page.getByRole('contentinfo').getByRole('button', { name: 'Globals' }).click();
  await expect(page.getByRole('tab', { name: 'Globals' })).toBeVisible();
  await page.getByRole('button', { name: 'Home' }).click();
  const recent = page
    .getByRole('list', { name: 'Pick up where you left off' })
    .getByRole('listitem');
  await expect(recent).toHaveText([/^Globals/]);
});
