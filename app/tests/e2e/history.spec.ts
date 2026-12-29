import { readFile } from 'node:fs/promises';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import { blankRequest } from '../../src/state/blank';
import { expect, test } from './app';
import { fillSample } from './sample';

const address = (page: Page) =>
  page.getByRole('combobox', { name: 'URL' }).filter({ visible: true });
const status = (page: Page, text: string) =>
  page.getByText(text, { exact: true }).filter({ visible: true });
const sent = (page: Page, name: string | RegExp) =>
  page.getByRole('listbox', { name: 'Sends', exact: true }).getByRole('option', { name });

async function openTree(page: Page) {
  await page.getByRole('treeitem', { name: /API cửa hàng/ }).click();
  await page.getByRole('treeitem', { name: 'Sách' }).click();
}

/** Opens the request in the tree, sends, and waits for a status code. */
async function send(page: Page, name: string, result = '200 OK') {
  await page.getByRole('treeitem', { name: new RegExp(name) }).click();
  await expect(page.getByRole('textbox', { name: 'Request name' })).toHaveValue(name);
  await page.keyboard.press('Meta+Enter');
  await expect(status(page, result)).toBeVisible();
}

async function sendNew(page: Page, url: string, result: string) {
  await page.keyboard.press('Meta+t');
  await expect(address(page)).toBeFocused();
  await page.keyboard.type(url);
  await page.keyboard.press('Enter');
  await expect(status(page, result)).toBeVisible();
}

test('search sends without typing accents, reopen exactly as sent, and resend', async ({
  openApp,
  workspace,
  server,
}) => {
  await fillSample(workspace, server.url);
  const page = await openApp();
  await openTree(page);
  await send(page, 'Đăng nhập');
  await send(page, 'Danh sách sách');
  await sendNew(page, `${server.url}/echo?ma=42`, '200 OK');
  await address(page).press('Meta+ArrowRight');
  await page.keyboard.press('Backspace');
  await page.keyboard.type('3');
  await page.keyboard.press('Enter');
  await expect.poll(() => server.received.at(-1)?.path).toBe('/echo?ma=43');
  await page.keyboard.press('Meta+w');

  await page.keyboard.press('Meta+Shift+y');
  await expect(sent(page, /./)).toHaveCount(4);
  await page.getByRole('searchbox', { name: 'Search by name or URL' }).fill('dang NHAP');
  await expect(sent(page, /./)).toHaveCount(1);
  await expect(sent(page, /Đăng nhập/)).toBeVisible();
  await page.getByRole('searchbox', { name: 'Search by name or URL' }).fill('ma=42');
  await expect(sent(page, /./)).toHaveCount(1);
  await sent(page, /echo/).click();
  await expect(address(page)).toHaveText(`${server.url}/echo?ma=42`);
  // The latest one with nothing to warn about only records the time on the first row.
  await expect(page.getByText(/^Sent .*today/)).toBeVisible();
  await expect(page.getByText(/You're viewing the send at/)).toHaveCount(0);

  const before = server.received.length;
  await sent(page, /echo/).click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Send again' }).click();
  await expect(sent(page, /echo/)).toHaveCount(2);
  expect(server.received).toHaveLength(before + 1);
  expect(server.received.at(-1)?.path).toBe('/echo?ma=42');
  await expect(page.getByText(/You're viewing the send at/)).toHaveCount(0);
});

test('browsing unsaved sends leaves no drafts, editing makes one', async ({
  openApp,
  workspace,
  server,
}) => {
  for (const path of ['login', 'books', 'echo']) {
    const request = { doc: blankRequest({ url: `${server.url}/${path}` }) };
    await workspace.call('request.send', { send: path, request });
  }
  const page = await openApp();
  const tabs = page.getByRole('tablist', { name: 'Tabs' }).getByRole('tab');
  await page.keyboard.press('Meta+Shift+y');
  for (const path of ['login', 'books', 'echo']) {
    await sent(page, new RegExp(path)).click();
    await expect(address(page)).toHaveText(`${server.url}/${path}`);
  }
  await expect(tabs).toHaveCount(1);
  const drafts = page.getByRole('treeitem', { name: /Drafts/ });
  const showTree = () => page.getByRole('button', { name: 'Items', exact: true }).click();
  await showTree();
  await expect(page.getByText('No collections yet', { exact: true })).toBeVisible();
  await expect(drafts).toHaveCount(0);

  await address(page).press('Meta+ArrowRight');
  await page.keyboard.type('?moi=1');
  await expect(drafts).toContainText('1');
  await page.keyboard.press('Meta+w');
  await expect(tabs).toHaveCount(0);
  await expect(page.getByRole('treeitem', { name: /echo/ })).toBeVisible();
});

test('select three sends and save into a collection, in the order sent', async ({
  openApp,
  workspace,
  server,
}) => {
  const { books } = await fillSample(workspace, server.url);
  const page = await openApp();
  await sendNew(page, `${server.url}/login`, '200 OK');
  await sendNew(page, `${server.url}/books`, '200 OK');
  await sendNew(page, `${server.url}/khong-co`, '404 Not Found');
  await page.keyboard.press('Meta+Shift+y');
  await sent(page, /khong-co/).click();
  await sent(page, /login/).click({ modifiers: ['Shift'] });
  await page
    .getByRole('toolbar', { name: 'Actions for the selected rows' })
    .getByRole('button', { name: 'Save to collection…' })
    .click();
  const dialog = page.getByRole('dialog', { name: 'Save 3 requests to a collection' });
  await dialog.getByRole('button', { name: 'API cửa hàng' }).click();
  await dialog.getByRole('button', { name: 'Sách' }).click();
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(page.getByText('Saved 3 requests to “Sách”')).toBeVisible();
  const added = async () => {
    const { nodes } = await workspace.call('workspace.tree', {});
    return (nodes[books]?.children ?? []).slice(5).map((id) => nodes[id]?.name);
  };
  expect(await added()).toEqual(['/login', '/books', '/khong-co']);
  await page.getByRole('button', { name: 'Undo' }).click();
  await expect.poll(added).toEqual([]);
});

test('view an older send of a request, go back to latest, restore and undo', async ({
  openApp,
  workspace,
  server,
}) => {
  await fillSample(workspace, server.url);
  const page = await openApp();
  await sendNew(page, `${server.url}/books`, '200 OK');
  await page.keyboard.press('Meta+s');
  const dialog = page.getByRole('dialog', { name: 'Save request' });
  await dialog.getByText('API cửa hàng').click();
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(status(page, '200 OK')).toBeVisible();
  await address(page).click();
  await page.keyboard.press('Meta+ArrowRight');
  await page.keyboard.type('/99');
  await page.keyboard.press('Enter');
  await expect(status(page, '404 Not Found')).toBeVisible();

  await page.getByRole('button', { name: "This request's sends" }).click();
  const sends = page.getByRole('listbox', { name: "This request's sends" });
  await expect(sends.getByRole('option')).toHaveCount(2);
  await sends.getByRole('option', { name: /200/ }).click();
  await expect(page.getByText(/You're viewing the send at/)).toBeVisible();
  await expect(status(page, '200 OK')).toBeVisible();
  await expect(page.getByText('Dế Mèn phiêu lưu ký').first()).toBeVisible();
  await expect(address(page)).toHaveText(`${server.url}/books/99`);

  await page.getByRole('button', { name: 'Back to newest' }).click();
  await expect(status(page, '404 Not Found')).toBeVisible();
  await expect(page.getByText(/You're viewing the send at/)).toHaveCount(0);

  await page.keyboard.press('Meta+Alt+[');
  await expect(status(page, '200 OK')).toBeVisible();
  await page.getByRole('button', { name: 'Restore request' }).click();
  await expect(address(page)).toHaveText(`${server.url}/books`);
  await page.getByRole('button', { name: 'Undo' }).click();
  await expect(address(page)).toHaveText(`${server.url}/books/99`);
});

test('reopening the app still shows last results; delete a send and undo', async ({
  openApp,
  workspace,
  server,
}) => {
  await fillSample(workspace, server.url);
  const page = await openApp();
  await openTree(page);
  await send(page, 'Đăng nhập');
  // Open tabs and panels are recorded a little late.
  await page.waitForTimeout(600);
  await page.reload();
  await expect(page.getByText(/Last send,/)).toBeVisible();
  // For skimming only: the body text is seen, with no response being viewed.
  const last = page.getByRole('region', { name: 'Body of the last send' });
  await expect(last).toContainText('"token": "abc123"');
  await expect(page.getByRole('tablist', { name: 'Response sections' })).toHaveCount(0);
  await page.getByRole('button', { name: 'View' }).click();
  await expect(status(page, '200 OK')).toBeVisible();
  await expect(page.getByText('abc123')).toBeVisible();

  await page.keyboard.press('Meta+Shift+y');
  await sent(page, /Đăng nhập/).click();
  await page.keyboard.press('Meta+Backspace');
  await expect(page.getByText('Nothing sent yet')).toBeVisible();
  await page.getByRole('button', { name: 'Undo' }).click();
  await expect(sent(page, /Đăng nhập/)).toBeVisible();
});

test('drag a send over the Collections icon and drop it into a folder', async ({
  openApp,
  workspace,
  server,
}) => {
  const { books } = await fillSample(workspace, server.url);
  const page = await openApp();
  await page.getByRole('treeitem', { name: /API cửa hàng/ }).click();
  await sendNew(page, `${server.url}/login`, '200 OK');
  await page.keyboard.press('Meta+Shift+y');
  await sent(page, /login/).hover();
  await page.mouse.down();
  const rail = page.getByRole('navigation', { name: 'Main sections' });
  await rail.getByRole('button', { name: 'Items', exact: true }).hover();
  await rail
    .getByRole('button', { name: 'Items', exact: true })
    .hover({ position: { x: 12, y: 12 } });
  const folder = page.getByRole('treeitem', { name: 'Sách' });
  await expect(folder).toBeVisible();
  await folder.hover();
  await folder.hover({ position: { x: 60, y: 14 } });
  await page.mouse.up();
  await expect(page.getByText('Saved 1 request to “Sách”')).toBeVisible();
  const { nodes } = await workspace.call('workspace.tree', {});
  expect(nodes[nodes[books]?.children.at(-1) ?? '']?.name).toBe('/login');
});

test('dragging across an icon and on does not open that section', async ({
  openApp,
  workspace,
  server,
}) => {
  await fillSample(workspace, server.url);
  const page = await openApp();
  await sendNew(page, `${server.url}/login`, '200 OK');
  await page.keyboard.press('Meta+Shift+y');
  await sent(page, /login/).hover();
  await page.mouse.down();
  const rail = page.getByRole('navigation', { name: 'Main sections' });
  const icon = await rail.getByRole('button', { name: 'Items', exact: true }).boundingBox();
  if (!icon) throw new Error('không thấy biểu tượng Mục');
  const middle = icon.y + icon.height / 2;
  await page.mouse.move(icon.x + 2, middle);
  await page.mouse.move(icon.x + icon.width / 2, middle, { steps: 3 });
  await page.mouse.move(icon.x + 300, middle + 200, { steps: 3 });
  // Longer than the time to hold still over the icon.
  await page.waitForTimeout(700);
  await page.mouse.up();
  await expect(rail.getByRole('button', { name: 'History' })).toHaveAttribute(
    'aria-pressed',
    'true',
  );
});

test('send then save the response to a file by shortcut', async ({
  openApp,
  workspace,
  server,
  bridge,
}) => {
  await fillSample(workspace, server.url);
  const page = await openApp();
  await sendNew(page, `${server.url}/books`, '200 OK');
  await page.keyboard.press('Meta+Shift+Enter');
  const path = join(bridge.folder, 'sách.json');
  await page.getByLabel('Full path').fill(path);
  await page.keyboard.press('Enter');
  await expect(page.getByText('Response saved')).toBeVisible();
  expect(JSON.parse(await readFile(path, 'utf8')).total).toBe(24);
});
