import type { Page } from '@playwright/test';
import { blankRequest } from '../../src/state/blank';
import { expect, test } from './app';
import { fillSample } from './sample';

const code = (page: Page) => page.getByRole('textbox', { name: 'Code for the request' });

async function pickLanguage(page: Page, language: string, library: string) {
  await page.getByRole('combobox', { name: 'Code language' }).click();
  await page.getByPlaceholder('Find a language or library').fill(`${language} ${library}`);
  const group = page.getByRole('group', { name: language, exact: true });
  await group.getByRole('option', { name: library, exact: true }).click();
}

test("view a request's code in many languages without showing secrets, and the app remembers the style", async ({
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
  await expect(page.getByRole('combobox', { name: 'URL' })).toBeVisible();

  await page.keyboard.press('Meta+Alt+C');
  // Opened by key it starts on the copy button, so Enter copies.
  await expect(page.getByRole('button', { name: 'Copy code' })).toBeFocused();
  await expect(code(page)).toContainText(`${server.url}/echo`);
  await expect(code(page)).toContainText("--user 'an:{{token}}'");
  await expect(page.getByText('Secret variables are left as names: {{token}}.')).toBeVisible();

  await pickLanguage(page, 'Go', 'net/http');
  await expect(code(page)).toContainText('func main()');
  await expect(code(page)).not.toContainText('bi-mat-1');

  await pickLanguage(page, 'HTTP', 'HTTP/1.1');
  await expect(code(page)).toContainText('Authorization: Basic ****');
  await expect(
    page.getByText(/Basic Auth is computed from secrets|part is computed from secrets/),
  ).toBeVisible();

  await page.getByRole('combobox', { name: 'URL' }).click();
  await page.keyboard.press('End');
  await page.keyboard.type('/sua');
  await expect(code(page)).toContainText('GET /echo/sua HTTP/1.1');

  await pickLanguage(page, 'Shell', 'cURL');
  await page.getByRole('button', { name: 'Code style' }).click();
  await page.getByRole('switch', { name: 'Use long flags' }).click();
  await page.keyboard.press('Escape');
  await expect(code(page)).toContainText('curl -L ');

  await page.getByRole('button', { name: 'Include secret values' }).click();
  await expect(page.getByText(/This code contains secret values/)).toBeVisible();
  await expect(code(page)).toContainText("-u 'an:bi-mat-1'");

  await page.waitForTimeout(500);
  await page.reload();
  await expect(code(page)).toContainText('curl -L ');
  await expect(code(page)).toContainText("-u 'an:{{token}}'");
  await expect(page.getByText(/This code contains secret values/)).toBeHidden();
});

test('when the server set a cookie the Code panel says the code does not carry it', async ({
  openApp,
  workspace,
  server,
}) => {
  await fillSample(workspace, server.url);
  const page = await openApp();
  await page.getByRole('treeitem', { name: /API cửa hàng/ }).click();
  await page.getByRole('treeitem', { name: /Đăng nhập/ }).dblclick();
  await expect(page.getByRole('combobox', { name: 'URL' })).toBeVisible();
  await page.keyboard.press('Meta+Alt+C');
  await expect(code(page)).toContainText(`${server.url}/login`);
  await expect(page.getByText(/the app adds saved cookies/)).toBeHidden();
  await page.getByRole('button', { name: 'Send', exact: true }).click();
  await expect(page.getByText(/the app adds saved cookies: session, theme\./)).toBeVisible();
  await expect(code(page)).not.toContainText('s-1');
});

test('copy a cURL command right from the tree without opening the request', async ({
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
  await page.getByRole('menuitem', { name: 'Copy as cURL' }).click();
  await expect(page.getByText('cURL command copied')).toBeVisible();
  const copied = await page.evaluate(() => (window as unknown as { copied: string[] }).copied);
  expect(copied).toHaveLength(1);
  expect(copied[0]).toContain(`curl --location '${server.url}/login'`);
  expect(copied[0]).toContain("--header 'X-Client: s1post'");
});

test('turn a cURL command copied elsewhere into code, then open it as a request', async ({
  openApp,
  workspace,
  server,
}) => {
  await fillSample(workspace, server.url);
  const page = await openApp();
  const line = `curl '${server.url}/echo?ten=an' -H 'Authorization: Bearer abc-123' -d 'x={{y}}'`;
  await page.keyboard.press('Meta+k');
  await expect(
    page.getByRole('combobox', { name: /Find a request|Search requests/ }),
  ).toBeFocused();
  await page.keyboard.insertText(line);
  const rows = page.getByRole('option');
  await expect(rows.first()).toContainText('Create a request from the cURL command');
  await rows.filter({ hasText: 'Convert a cURL command to code' }).click();

  const dialog = page.getByRole('dialog', { name: 'Convert a cURL command to code' });
  const command = dialog.getByRole('textbox', { name: 'cURL command' });
  await expect(command).toHaveValue(line);
  await expect(code(page)).toContainText('import requests');
  await pickLanguage(page, 'JavaScript', 'fetch');
  await expect(code(page)).toContainText('fetch(');
  await expect(code(page)).toContainText('Bearer abc-123');
  await expect(code(page)).toContainText('{{y}}');

  await command.fill("curl 'https://a.test");
  await expect(dialog.getByRole('alert')).toContainText('quote is opened');
  const make = dialog.getByRole('button', { name: 'Create a request from the cURL command' });
  await expect(make).toBeDisabled();
  await command.fill(line);
  await expect(make).toBeEnabled();
  await make.click();
  await expect(dialog).toBeHidden();
  await expect(page.getByRole('combobox', { name: 'URL' })).toContainText('/echo');
});

test('every language of the engine can write code and is highlighted', async ({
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
  await expect(page.getByRole('combobox', { name: 'URL' })).toBeVisible();
  await page.keyboard.press('Meta+Alt+C');
  const targets = await workspace.call('snippet.targets');
  for (const { id, library, language } of targets) {
    await pickLanguage(page, language, library);
    await expect(page.getByRole('combobox', { name: 'Code language' })).toHaveText(
      `${language} ${library}`,
    );
    await expect(code(page)).toContainText('Nhật ký trong tù');
    await expect(code(page).locator('span[class]').first(), id).toBeVisible();
  }
});
