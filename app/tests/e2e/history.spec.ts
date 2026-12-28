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

/** Mở request trong cây rồi gửi, và đợi tới khi có mã trạng thái. */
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

test('tìm lần gửi bằng chữ không dấu, mở lại đúng như lúc gửi rồi gửi lại', async ({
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
  // Đúng lần mới nhất và không có gì phải cảnh báo, nên chỉ ghi giờ trên hàng đầu.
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

test('lướt qua các lần gửi chưa lưu không để lại nháp, sửa rồi mới thành nháp', async ({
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

test('chọn ba lần gửi rồi lưu vào collection, theo đúng thứ tự đã gửi', async ({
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

test('xem lần gửi cũ của một request, về bản mới nhất, khôi phục rồi hoàn tác', async ({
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

test('mở lại app vẫn xem được kết quả lần trước; xóa một lần gửi rồi hoàn tác', async ({
  openApp,
  workspace,
  server,
}) => {
  await fillSample(workspace, server.url);
  const page = await openApp();
  await openTree(page);
  await send(page, 'Đăng nhập');
  // Tab và khung đang mở được ghi trễ một chút.
  await page.waitForTimeout(600);
  await page.reload();
  await expect(page.getByText(/Last send,/)).toBeVisible();
  // Chỉ để đọc lướt: chữ của body đã thấy, mà chưa có response nào đang xem.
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

test('kéo một lần gửi qua biểu tượng Collections rồi thả vào folder', async ({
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

test('kéo ngang qua một biểu tượng rồi đi tiếp thì mục đó không tự mở', async ({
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
  // Lâu hơn thời gian phải giữ yên trên biểu tượng.
  await page.waitForTimeout(700);
  await page.mouse.up();
  await expect(rail.getByRole('button', { name: 'History' })).toHaveAttribute(
    'aria-pressed',
    'true',
  );
});

test('gửi rồi lưu thẳng response thành file bằng phím tắt', async ({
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
