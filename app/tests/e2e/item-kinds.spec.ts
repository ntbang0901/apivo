import { readFile, writeFile } from 'node:fs/promises';
import { dirname, join } from 'node:path';
import type { Page } from '@playwright/test';
import { blankCollection } from '../../src/state/blank';
import { socket } from '../kinds';
import { expect, type TestWorkspace, test } from './app';
import { fillSample } from './sample';

const NAME = 'Giá trực tiếp 📈';

/** Một file WebSocket nằm cạnh các request của collection mẫu. */
async function fill(workspace: TestWorkspace, server: string) {
  const sample = await fillSample(workspace, server);
  const doc = socket({
    name: NAME,
    url: '{{host}}/gia',
    message: { type: 'json', text: '{ "may": "{{host}}" }' },
  });
  const id = await workspace.add(doc, { parent: sample.collection });
  const { path } = await workspace.call('item.read', { id });
  return { ...sample, id, path };
}

const row = (page: Page, name: string | RegExp) => page.getByRole('treeitem', { name });
const parentOf = async (workspace: TestWorkspace, id: string) =>
  (await workspace.call('workspace.tree', {})).nodes[id]?.parent;

test('file WebSocket mở được, kéo thả, nhân đôi, xóa rồi lấy lại như một mục', async ({
  openApp,
  workspace,
  server,
}) => {
  const { id, books, collection } = await fill(workspace, server.url);
  const page = await openApp();
  await row(page, /API cửa hàng/).click();
  await row(page, NAME).click();
  await expect(page.getByRole('combobox', { name: 'Địa chỉ' })).toContainText('/gia');
  await expect(page.getByRole('button', { name: 'Nối', exact: true })).toBeVisible();

  await row(page, NAME).dragTo(page.getByRole('treeitem', { name: /^Sách/ }));
  await expect.poll(() => parentOf(workspace, id)).toBe(books);
  await row(page, NAME).click();
  await page.keyboard.press('Meta+d');
  await expect(row(page, new RegExp(NAME))).toHaveCount(2);
  await page.keyboard.press('Meta+Backspace');
  await expect(row(page, new RegExp(NAME))).toHaveCount(1);

  await page.getByRole('button', { name: 'Việc khác với cây' }).click();
  await page.getByRole('menuitem', { name: 'Thùng rác' }).click();
  await page.getByRole('listbox', { name: 'Thùng rác' }).getByRole('option').click();
  const preview = page.getByRole('region', { name: 'Xem trước' });
  await preview.getByRole('button', { name: 'Khôi phục', exact: true }).click();
  await expect(row(page, new RegExp(NAME))).toHaveCount(2);
  const { nodes } = await workspace.call('workspace.tree', {});
  expect(nodes[books]?.children.map((child) => nodes[child]?.kind)).toContain('websocket');
  expect(nodes[collection]?.children).not.toContain(id);
});

test('tìm và thay, đổi tên biến, sửa ngoài app đều tới file WebSocket, file loại lạ để yên', async ({
  openApp,
  workspace,
  server,
}) => {
  const { id, path } = await fill(workspace, server.url);
  const stranger = join(dirname(path), 'la.yaml');
  const written = 'kind: la\nname: Loại lạ\nurl: "{{host}}/gia"\n';
  await writeFile(stranger, written);
  const page = await openApp();
  await row(page, /API cửa hàng/).click();

  // File viết bằng loại app chưa biết vẫn được báo là hỏng, và không bị ghi đè.
  await row(page, /File bị hỏng/).click();
  await expect(page.getByRole('tabpanel').filter({ visible: true })).toContainText(
    'this app version cannot open the kind "la"',
  );

  await page.keyboard.press('Meta+Shift+F');
  await page.keyboard.type('/gia');
  await page.getByRole('button', { name: 'Mở ô thay' }).click();
  await page.getByRole('textbox', { name: 'Thay bằng' }).fill('/bang-gia');
  await page.getByRole('button', { name: /^Thay \d+ chỗ/ }).click();
  await expect.poll(() => readFile(path, 'utf8')).toContain('{{host}}/bang-gia');

  const uses = await workspace.call('workspace.tree', {});
  const collection = uses.nodes[id]?.parent ?? '';
  await workspace.call('variables.rename', {
    scope: collection,
    name: 'host',
    to: 'may',
    others: [],
    drafts: [],
  });
  await expect.poll(() => readFile(path, 'utf8')).toContain('{{may}}/bang-gia');
  expect((await workspace.call('item.read', { id })).doc).toMatchObject({
    message: { text: '{ "may": "{{may}}" }' },
  });

  await page.getByRole('button', { name: 'Mục', exact: true }).click();
  await row(page, NAME).click();
  const address = page.getByRole('combobox', { name: 'Địa chỉ' }).filter({ visible: true });
  await expect(address).toContainText('{{may}}/bang-gia');
  // Đang gõ dở một tin thì file bị sửa ở ngoài: cả hai thay đổi đều phải còn.
  await page.getByRole('textbox', { name: 'Nội dung tin' }).fill('đang gõ dở');
  const text = await readFile(path, 'utf8');
  await writeFile(path, text.replace('/bang-gia', '/sua-ngoai-app'));
  await expect(address).toContainText('{{may}}/sua-ngoai-app');
  await expect(page.getByRole('textbox', { name: 'Nội dung tin' })).toContainText('đang gõ dở');
  expect(await readFile(stranger, 'utf8')).toBe(written);
});

test('chuyển sang workspace khác, rồi nhập lại từ chính file đó', async ({
  openApp,
  workspace,
  server,
  bridge,
}) => {
  const { id, path } = await fill(workspace, server.url);
  const file = join(bridge.folder, 'gia.yaml');
  await writeFile(file, await readFile(path, 'utf8'));
  const other = await bridge.call('workspace.create', {
    path: join(bridge.folder, 'kho'),
    name: 'Kho hàng',
  });
  const doc = { kind: 'collection' as const, ...blankCollection('Nhận') };
  await bridge.call('item.create', { doc, place: {} }, other.id);
  const page = await openApp();
  await row(page, /API cửa hàng/).click();
  await row(page, NAME).click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Chuyển tới…' }).click();
  const dialog = page.getByRole('dialog');
  await dialog.getByRole('combobox', { name: 'Workspace' }).click();
  await page.getByRole('option', { name: /Kho hàng/ }).click();
  await dialog.getByText('Nhận').click();
  await dialog.getByRole('button', { name: 'Chuyển', exact: true }).click();
  await expect(row(page, NAME)).toHaveCount(0);
  const there = await bridge.call('workspace.tree', {}, other.id);
  expect(Object.values(there.nodes).find((node) => node?.name === NAME)?.kind).toBe('websocket');
  await expect.poll(() => parentOf(workspace, id)).toBeUndefined();

  await page.keyboard.press('Meta+o');
  await page.getByRole('button', { name: 'Chọn file', exact: true }).click();
  await page.getByRole('textbox', { name: 'Đường dẫn đầy đủ' }).fill(file);
  await page.keyboard.press('Enter');
  const preview = page.getByRole('dialog', { name: 'Xem trước khi nhập' });
  await preview.getByRole('button', { name: /^Nhập 1 / }).click();
  await expect
    .poll(async () => {
      const { nodes } = await workspace.call('workspace.tree', {});
      return Object.values(nodes).filter((node) => node?.kind === 'websocket').length;
    })
    .toBe(1);
});

test('request HTTP cũ mở ra rồi lưu lại thì file không đổi một byte', async ({
  openApp,
  workspace,
  server,
}) => {
  const { login } = await fillSample(workspace, server.url);
  const { path } = await workspace.call('item.read', { id: login });
  const before = await readFile(path, 'utf8');
  const page = await openApp();
  await row(page, /API cửa hàng/).click();
  await row(page, /Đăng nhập/).click();
  const address = page.getByRole('combobox', { name: 'Địa chỉ' }).filter({ visible: true });
  await address.click();
  await page.keyboard.press('Meta+ArrowRight');
  await page.keyboard.type('x');
  await page.keyboard.press('Meta+s');
  await expect.poll(() => readFile(path, 'utf8')).not.toBe(before);
  await page.keyboard.press('Backspace');
  await page.keyboard.press('Meta+s');
  await expect.poll(() => readFile(path, 'utf8')).toBe(before);
});
