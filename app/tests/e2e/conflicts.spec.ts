import { readFile, rm, writeFile } from 'node:fs/promises';
import type { Page } from '@playwright/test';
import type { RequestDoc } from '../../src/engine/api';
import { expect, type TestWorkspace, test } from './app';
import { fillSample } from './sample';

const address = (page: Page) =>
  page.getByRole('combobox', { name: 'Địa chỉ' }).filter({ visible: true });

/** Mở "Đăng nhập", gõ thêm vào URL, rồi có người sửa file của nó ở ngoài app. */
async function setUp(page: Page, workspace: TestWorkspace, id: string) {
  const { path } = await workspace.call('item.read', { id });
  await page.getByRole('treeitem', { name: /API cửa hàng/ }).click();
  await page.getByRole('treeitem', { name: /Đăng nhập/ }).click();
  await address(page).click();
  await page.keyboard.press('Meta+ArrowRight');
  await page.keyboard.type('/cua-toi');
  const rewrite = async (change: (text: string) => string) =>
    writeFile(path, change(await readFile(path, 'utf8')));
  const url = () =>
    workspace.call('item.read', { id }).then(({ doc }) => (doc as unknown as RequestDoc).url);
  return { path, rewrite, url };
}

const edited = (text: string) => text.replace('/login', '/login/cua-file');

test('sửa hai chỗ khác nhau thì tự ghép, không mất bên nào', async ({
  openApp,
  workspace,
  server,
}) => {
  const { login } = await fillSample(workspace, server.url);
  const page = await openApp();
  const { path, rewrite } = await setUp(page, workspace, login);
  await rewrite((text) => `${text}description: Ghi ở ngoài app\n`);
  await expect(page.getByText('Đã ghép bản mới trong file vào “Đăng nhập”')).toBeVisible();
  await expect(address(page)).toHaveText('{{host}}/login/cua-toi');
  await page.keyboard.press('Meta+s');
  await expect.poll(() => readFile(path, 'utf8')).toContain('/login/cua-toi');
  expect(await readFile(path, 'utf8')).toContain('Ghi ở ngoài app');
});

test('sửa cùng một chỗ thì cho xem hai bản, giữ bản nào thì file có đúng bản đó', async ({
  openApp,
  workspace,
  server,
}) => {
  const { login } = await fillSample(workspace, server.url);
  const page = await openApp();
  const { rewrite, url } = await setUp(page, workspace, login);
  await rewrite(edited);
  await page.getByRole('button', { name: 'Xem hai bản và chọn' }).click();
  const dialog = page.getByRole('dialog');
  await expect(dialog).toContainText('Hai bên cùng sửa: URL');
  await expect(dialog.getByRole('textbox', { name: 'Bản của tôi' })).toContainText('cua-toi');
  await expect(dialog.getByRole('textbox', { name: 'Bản trong file' })).toContainText('cua-file');
  await page.keyboard.press('Escape');
  await expect(address(page)).toHaveText('{{host}}/login/cua-toi');

  await address(page).click();
  await page.keyboard.press('Meta+s');
  await dialog.getByRole('button', { name: 'Giữ bản của tôi' }).click();
  await expect.poll(url).toBe('{{host}}/login/cua-toi');
  await expect(page.getByRole('button', { name: 'Xem hai bản và chọn' })).toHaveCount(0);
});

test('lấy bản trong file thì vẫn hoàn tác được', async ({ openApp, workspace, server }) => {
  const { login } = await fillSample(workspace, server.url);
  const page = await openApp();
  const { rewrite } = await setUp(page, workspace, login);
  await rewrite(edited);
  await page.getByRole('button', { name: 'Xem hai bản và chọn' }).click();
  await page.getByRole('button', { name: 'Lấy bản trong file' }).click();
  await expect(address(page)).toHaveText('{{host}}/login/cua-file');
  await page.getByRole('button', { name: 'Hoàn tác' }).click();
  await expect(address(page)).toHaveText('{{host}}/login/cua-toi');
});

test('giữ cả hai: bản của tôi thành request mới ở ngay cạnh', async ({
  openApp,
  workspace,
  server,
}) => {
  const { login } = await fillSample(workspace, server.url);
  const page = await openApp();
  const { rewrite, url } = await setUp(page, workspace, login);
  await rewrite(edited);
  await page.getByRole('button', { name: 'Xem hai bản và chọn' }).click();
  await page.getByRole('button', { name: 'Lưu bản của tôi thành request mới' }).click();
  await expect(page.getByRole('treeitem', { name: /Đăng nhập \(bản của tôi\)/ })).toBeVisible();
  await expect(address(page)).toHaveText('{{host}}/login/cua-toi');
  expect(await url()).toBe('{{host}}/login/cua-file');
});

test('cùng một request mở ở hai cửa sổ: lưu bên này thì bên kia ghép vào', async ({
  openApp,
  workspace,
  server,
  bridge,
  context,
}) => {
  await fillSample(workspace, server.url);
  const first = await openApp();
  const second = await context.newPage();
  await second.goto(bridge.url);
  for (const page of [first, second]) {
    const row = page.getByRole('treeitem', { name: /Đăng nhập/ });
    if (!(await row.isVisible()))
      await page.getByRole('treeitem', { name: /API cửa hàng/ }).click();
    await row.click();
    await expect(address(page)).toHaveText('{{host}}/login');
  }
  await address(first).click();
  await first.keyboard.press('Meta+ArrowRight');
  await first.keyboard.type('/cua-so-1');
  await second.getByRole('button', { name: 'Method: GET' }).click();
  await second.getByRole('menuitemradio', { name: 'PUT' }).click();
  await first.keyboard.press('Meta+s');
  await expect(address(second)).toHaveText('{{host}}/login/cua-so-1');
  await expect(second.getByRole('button', { name: 'Method: PUT' })).toBeVisible();
});

test('file đổi tiếp trong lúc đang chọn thì xem lại bản mới, không lấy nhầm bản cũ', async ({
  openApp,
  workspace,
  server,
}) => {
  const { login } = await fillSample(workspace, server.url);
  const page = await openApp();
  const { rewrite } = await setUp(page, workspace, login);
  await rewrite(edited);
  await page.getByRole('button', { name: 'Xem hai bản và chọn' }).click();
  const theirs = page.getByRole('dialog').getByRole('textbox', { name: 'Bản trong file' });
  await expect(theirs).toContainText('cua-file');
  await rewrite((text) => text.replace('/cua-file', '/ban-moi-nhat'));
  await page.getByRole('button', { name: 'Lấy bản trong file' }).click();
  await expect(theirs).toContainText('ban-moi-nhat');
  await page.getByRole('button', { name: 'Lấy bản trong file' }).click();
  await expect(address(page)).toHaveText('{{host}}/login/ban-moi-nhat');
});

test('file bị xóa trong lúc đang chọn thì chữ của tôi còn nguyên và lưu lại được', async ({
  openApp,
  workspace,
  server,
}) => {
  const { login } = await fillSample(workspace, server.url);
  const page = await openApp();
  const { path, rewrite } = await setUp(page, workspace, login);
  await rewrite(edited);
  await page.getByRole('button', { name: 'Xem hai bản và chọn' }).click();
  await expect(page.getByRole('dialog')).toContainText('Hai bên cùng sửa: URL');
  await rm(path);
  await expect(page.getByRole('treeitem', { name: /Đăng nhập/ })).toHaveCount(0);
  await page.getByRole('button', { name: 'Giữ bản của tôi' }).click();
  await expect(address(page)).toHaveText('{{host}}/login/cua-toi');
  await page.getByRole('button', { name: 'Giữ thành request chưa lưu' }).click();
  await expect(page.getByText('Đã giữ lại thành request chưa lưu')).toBeVisible();
  await expect(address(page)).toHaveText('{{host}}/login/cua-toi');
});
