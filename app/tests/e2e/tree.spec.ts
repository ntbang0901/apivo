import type { Page } from '@playwright/test';
import { blankCollection, blankFolder } from '../../src/state/blank';
import { expect, test } from './app';
import { fillSample } from './sample';

test('rename, duplicate, delete and restore by keyboard only', async ({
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
  await page.getByRole('button', { name: 'Undo' }).click();
  await expect(row('Vào cửa')).toHaveCount(2);
});

test('drag a request to another folder', async ({ openApp, workspace, server }) => {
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

/** Records every shape change of the tree, to see frames that only flash. */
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

test('adding into a closed folder opens it at once, flashing no other shape', async ({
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
  await pick('Sách', 'Add folder');
  await expect(field).toBeFocused();
  await expect(field).toHaveValue('New folder');
  await expect(row('Sách cũ')).toHaveAttribute('aria-expanded', 'false');
  expect(await recorded(page)).toHaveLength(2);
  await page.keyboard.type('Truyện');
  await page.keyboard.press('Enter');
  await expect(row('Truyện')).toHaveAttribute('aria-selected', 'true');

  await pick('Truyện', 'Add request');
  await expect(row('Truyện')).toHaveAttribute('aria-expanded', 'true');
  await expect(page.getByRole('treeitem', { selected: true })).toHaveAttribute('aria-level', '4');
  expect(await recorded(page)).toHaveLength(2);
});
