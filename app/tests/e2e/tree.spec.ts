import type { Page } from '@playwright/test';
import { blankCollection, blankFolder } from '../../src/state/blank';
import { expect, test } from './app';
import { fillSample } from './sample';

test('đổi tên, nhân đôi, xóa rồi lấy lại, chỉ bằng bàn phím', async ({
  openApp,
  workspace,
  server,
}) => {
  await fillSample(workspace, server.url);
  const page = await openApp();
  const row = (name: string) => page.getByRole('treeitem', { name: new RegExp(name) });
  await row('API cửa hàng').click();
  await row('Đăng nhập').click();
  await page.keyboard.press('F2');
  await page.keyboard.press('Meta+a');
  await page.keyboard.type('Vào cửa');
  await page.keyboard.press('Enter');
  await expect(row('Vào cửa')).toBeVisible();
  await expect(row('Đăng nhập')).toHaveCount(0);

  await page.keyboard.press('Meta+d');
  await expect(row('Vào cửa')).toHaveCount(2);

  await page.keyboard.press('Meta+Backspace');
  await expect(row('Vào cửa')).toHaveCount(1);
  await page.getByRole('button', { name: 'Hoàn tác' }).click();
  await expect(row('Vào cửa')).toHaveCount(2);
});

test('kéo một request sang folder khác', async ({ openApp, workspace, server }) => {
  const { books, login } = await fillSample(workspace, server.url);
  const page = await openApp();
  await page.getByRole('treeitem', { name: /API cửa hàng/ }).click();
  await page
    .getByRole('treeitem', { name: /Đăng nhập/ })
    .dragTo(page.getByRole('treeitem', { name: 'Sách' }));
  await expect
    .poll(async () => (await workspace.call('workspace.tree', {})).nodes[login]?.parent)
    .toBe(books);
});

/** Ghi lại mỗi lần cây đổi hình, để thấy cả những khung hình chỉ lóe lên. */
const record = (page: Page) =>
  page.evaluate(() => {
    const frames: string[] = [];
    Object.assign(window, { frames });
    const look = () => {
      const rows = [...document.querySelectorAll('[role=treeitem]')].map((row) => {
        const input = row.querySelector('input');
        const name = input
          ? `[${input.value}]`
          : (row.querySelector('span + *')?.textContent ?? '');
        const isChosen = row.getAttribute('aria-selected') === 'true';
        return `${'>'.repeat(Number(row.getAttribute('aria-level')))}${name}${isChosen ? '*' : ''}`;
      });
      const now = rows.join(' ');
      if (now !== frames.at(-1)) frames.push(now);
      requestAnimationFrame(look);
    };
    look();
  });
const recorded = (page: Page) =>
  page.evaluate(() => (window as unknown as { frames: string[] }).frames);

test('thêm vào folder đang đóng thì nó mở ra ngay, không chớp qua hình nào khác', async ({
  openApp,
  workspace: { add },
}) => {
  const shop = await add({ kind: 'collection', ...blankCollection('Cửa hàng') });
  const books = await add({ kind: 'folder', ...blankFolder('Sách') }, { parent: shop });
  const old = await add({ kind: 'folder', ...blankFolder('Sách cũ') }, { parent: books });
  await add({ kind: 'folder', ...blankFolder('Thơ') }, { parent: old });
  const page = await openApp();
  const row = (name: string) => page.getByRole('treeitem', { name: new RegExp(`^${name}`) });
  const pick = async (name: string, command: string) => {
    await row(name).click({ button: 'right' });
    await record(page);
    await page.getByRole('menuitem', { name: command, exact: true }).click();
  };
  const field = page.getByRole('tree').getByRole('textbox');

  await row('Cửa hàng').click();
  await pick('Sách', 'Thêm folder');
  await expect(field).toBeFocused();
  await expect(field).toHaveValue('Folder mới');
  await expect(row('Sách cũ')).toHaveAttribute('aria-expanded', 'false');
  expect(await recorded(page)).toHaveLength(2);
  await page.keyboard.type('Truyện');
  await page.keyboard.press('Enter');
  await expect(row('Truyện')).toHaveAttribute('aria-selected', 'true');

  await pick('Truyện', 'Thêm request');
  await expect(row('Truyện')).toHaveAttribute('aria-expanded', 'true');
  await expect(page.getByRole('treeitem', { selected: true })).toHaveAttribute('aria-level', '4');
  expect(await recorded(page)).toHaveLength(2);
});
