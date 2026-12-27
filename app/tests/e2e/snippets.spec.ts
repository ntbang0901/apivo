import type { Page } from '@playwright/test';
import { blankRequest } from '../../src/state/blank';
import { expect, test } from './app';
import { fillSample } from './sample';

const code = (page: Page) => page.getByRole('textbox', { name: 'Mã của request' });

async function pickLanguage(page: Page, language: string, library: string) {
  await page.getByRole('combobox', { name: 'Ngôn ngữ của mã' }).click();
  await page.getByPlaceholder('Tìm ngôn ngữ hoặc thư viện').fill(`${language} ${library}`);
  const group = page.getByRole('group', { name: language, exact: true });
  await group.getByRole('option', { name: library, exact: true }).click();
}

test('xem mã của request bằng nhiều ngôn ngữ mà không lộ bí mật, và app nhớ cách viết', async ({
  openApp,
  workspace,
  server,
}) => {
  const { collection, local } = await fillSample(workspace, server.url);
  await workspace.call('state.set', { key: 'environment', value: local });
  const auth = { type: 'basic', username: 'an', password: '{{token}}' };
  const secret = blankRequest({ name: 'Kho kín', url: '{{host}}/echo', auth });
  await workspace.add({ kind: 'request', ...secret }, { parent: collection });
  const page = await openApp();
  await page.getByRole('treeitem', { name: /API cửa hàng/ }).click();
  await page.getByRole('treeitem', { name: /Kho kín/ }).dblclick();
  await expect(page.getByRole('combobox', { name: 'Địa chỉ' })).toBeVisible();

  await page.keyboard.press('Meta+Alt+C');
  // Mở bằng phím thì đứng sẵn ở nút chép, Enter là chép.
  await expect(page.getByRole('button', { name: 'Sao chép mã' })).toBeFocused();
  await expect(code(page)).toContainText(`${server.url}/echo`);
  await expect(code(page)).toContainText("--user 'an:{{token}}'");
  await expect(page.getByText('Biến bí mật còn để tên: {{token}}.')).toBeVisible();

  await pickLanguage(page, 'Go', 'net/http');
  await expect(code(page)).toContainText('func main()');
  await expect(code(page)).not.toContainText('bi-mat-1');

  await pickLanguage(page, 'HTTP', 'HTTP/1.1');
  await expect(code(page)).toContainText('Authorization: Basic ****');
  await expect(page.getByText(/Basic Auth được tính từ bí mật/)).toBeVisible();

  await page.getByRole('combobox', { name: 'Địa chỉ' }).click();
  await page.keyboard.press('End');
  await page.keyboard.type('/sua');
  await expect(code(page)).toContainText('GET /echo/sua HTTP/1.1');

  await pickLanguage(page, 'Shell', 'cURL');
  await page.getByRole('button', { name: 'Cách viết mã' }).click();
  await page.getByRole('switch', { name: 'Dùng tên cờ dài' }).click();
  await page.keyboard.press('Escape');
  await expect(code(page)).toContainText('curl -L ');

  await page.getByRole('button', { name: 'Kèm giá trị bí mật' }).click();
  await expect(page.getByText(/Mã này kèm giá trị bí mật/)).toBeVisible();
  await expect(code(page)).toContainText("-u 'an:bi-mat-1'");

  await page.waitForTimeout(500);
  await page.reload();
  await expect(code(page)).toContainText('curl -L ');
  await expect(code(page)).toContainText("-u 'an:{{token}}'");
  await expect(page.getByText(/Mã này kèm giá trị bí mật/)).toBeHidden();
});

test('gửi xong mà server đặt cookie thì khung Mã nhắc rằng mã không mang theo cookie đó', async ({
  openApp,
  workspace,
  server,
}) => {
  await fillSample(workspace, server.url);
  const page = await openApp();
  await page.getByRole('treeitem', { name: /API cửa hàng/ }).click();
  await page.getByRole('treeitem', { name: /Đăng nhập/ }).dblclick();
  await expect(page.getByRole('combobox', { name: 'Địa chỉ' })).toBeVisible();
  await page.keyboard.press('Meta+Alt+C');
  await expect(code(page)).toContainText(`${server.url}/login`);
  await expect(page.getByText(/tự kèm cookie/)).toBeHidden();
  await page.getByRole('button', { name: 'Gửi', exact: true }).click();
  await expect(page.getByText(/tự kèm cookie đã lưu: session, theme\./)).toBeVisible();
  await expect(code(page)).not.toContainText('s-1');
});

test('chép lệnh cURL ngay từ cây, chưa cần mở request', async ({
  openApp,
  workspace,
  server,
  context,
}) => {
  await context.grantPermissions(['clipboard-read', 'clipboard-write']).catch(() => {});
  await fillSample(workspace, server.url);
  const page = await openApp();
  await page.evaluate(() => {
    const copied: string[] = [];
    Object.assign(window, { copied });
    navigator.clipboard.writeText = async (text) => void copied.push(text);
  });
  await page.getByRole('treeitem', { name: /API cửa hàng/ }).click();
  await page.getByRole('treeitem', { name: /Đăng nhập/ }).click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Sao chép thành cURL' }).click();
  await expect(page.getByText('Đã sao chép lệnh cURL')).toBeVisible();
  const copied = await page.evaluate(() => (window as unknown as { copied: string[] }).copied);
  expect(copied).toHaveLength(1);
  expect(copied[0]).toContain(`curl --location '${server.url}/login'`);
  expect(copied[0]).toContain("--header 'X-Client: s1post'");
});

test('đổi lệnh cURL chép từ nơi khác sang mã, rồi mở lệnh đó thành request', async ({
  openApp,
  workspace,
  server,
}) => {
  await fillSample(workspace, server.url);
  const page = await openApp();
  const line = `curl '${server.url}/echo?ten=an' -H 'Authorization: Bearer abc-123' -d 'x={{y}}'`;
  await page.keyboard.press('Meta+k');
  await expect(page.getByRole('combobox', { name: /Tìm request/ })).toBeFocused();
  await page.keyboard.insertText(line);
  const rows = page.getByRole('option');
  await expect(rows.first()).toContainText('Tạo request từ lệnh cURL');
  await rows.filter({ hasText: 'Đổi lệnh cURL sang mã' }).click();

  const dialog = page.getByRole('dialog', { name: 'Đổi lệnh cURL sang mã' });
  const command = dialog.getByRole('textbox', { name: 'Lệnh cURL' });
  await expect(command).toHaveValue(line);
  await expect(code(page)).toContainText('import requests');
  await pickLanguage(page, 'JavaScript', 'fetch');
  await expect(code(page)).toContainText('fetch(');
  await expect(code(page)).toContainText('Bearer abc-123');
  await expect(code(page)).toContainText('{{y}}');

  await command.fill("curl 'https://a.test");
  await expect(dialog.getByRole('alert')).toContainText('dấu nháy');
  const make = dialog.getByRole('button', { name: 'Tạo request từ lệnh cURL' });
  await expect(make).toBeDisabled();
  await command.fill(line);
  await expect(make).toBeEnabled();
  await make.click();
  await expect(dialog).toBeHidden();
  await expect(page.getByRole('combobox', { name: 'Địa chỉ' })).toContainText('/echo');
});

test('ngôn ngữ nào của phần ruột cũng viết được mã và có màu', async ({
  openApp,
  workspace,
  server,
}) => {
  test.setTimeout(120_000);
  await fillSample(workspace, server.url);
  const page = await openApp();
  await page.getByRole('treeitem', { name: /API cửa hàng/ }).click();
  await page.getByRole('treeitem', { name: /Sách/ }).click();
  await page.getByRole('treeitem', { name: /Thêm sách/ }).dblclick();
  await expect(page.getByRole('combobox', { name: 'Địa chỉ' })).toBeVisible();
  await page.keyboard.press('Meta+Alt+C');
  const targets = await workspace.call('snippet.targets');
  for (const { id, library, language } of targets) {
    await pickLanguage(page, language, library);
    await expect(page.getByRole('combobox', { name: 'Ngôn ngữ của mã' })).toHaveText(
      `${language} ${library}`,
    );
    await expect(code(page)).toContainText('Nhật ký trong tù');
    await expect(code(page).locator('span[class]').first(), id).toBeVisible();
  }
});
