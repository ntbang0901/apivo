import { readFile, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import { expect, openTool, test } from './app';

const ok = (page: Page) => page.getByText('200 OK', { exact: true }).filter({ visible: true });
const row = (page: Page, name: string) =>
  page
    .getByRole('row')
    .filter({ has: page.getByRole('textbox', { name: `Value of ${name}`, exact: true }) });
const value = (page: Page, name: string) =>
  page.getByRole('textbox', { name: `Value of ${name}`, exact: true });

async function sendNew(page: Page, url: string) {
  await page.keyboard.press('Meta+t');
  await expect(page.getByRole('combobox', { name: 'URL' }).filter({ visible: true })).toBeFocused();
  await page.keyboard.type(url);
  await page.keyboard.press('Enter');
  await expect(ok(page)).toBeVisible();
}

test('signing in receives a cookie; edited in the store and sent, the server receives the new value', async ({
  openApp,
  server,
}) => {
  const page = await openApp();
  await sendNew(page, `${server.url}/login`);
  await openTool(page, 'Cookie jar');
  await expect(value(page, 'session')).toHaveValue('s-1');
  await expect(row(page, 'session').getByText('Session')).toBeVisible();
  await expect(row(page, 'session').getByRole('checkbox', { name: /HttpOnly/ })).toBeChecked();

  await value(page, 'session').fill('a;b');
  await value(page, 'session').press('Enter');
  await expect(row(page, 'session').getByRole('alert')).toBeVisible();
  await value(page, 'session').press('Escape');
  await expect(value(page, 'session')).toHaveValue('s-1');

  await value(page, 'session').fill('s-moi');
  await value(page, 'session').press('Enter');
  const name = row(page, 'session').getByRole('textbox', { name: 'Name', exact: true });
  await name.fill('phien');
  await name.press('Enter');
  await expect(value(page, 'phien')).toHaveValue('s-moi');
  await expect(
    row(page, 'phien').getByRole('textbox', { name: 'Name', exact: true }),
  ).toBeFocused();

  await sendNew(page, `${server.url}/echo`);
  const sent = String(server.received.at(-1)?.headers.cookie).split('; ').toSorted();
  expect(sent).toEqual(['phien=s-moi', 'theme=dark']);
});

test('delete one cookie, delete the whole store, then undo', async ({ openApp, server }) => {
  const page = await openApp();
  await sendNew(page, `${server.url}/login`);
  await openTool(page, 'Cookie jar');
  await page.getByRole('button', { name: 'Delete theme' }).click();
  await expect(value(page, 'theme')).toHaveCount(0);
  await page.getByRole('button', { name: 'Undo' }).click();
  await expect(value(page, 'theme')).toHaveValue('dark');

  await page.getByRole('button', { name: 'Delete all' }).click();
  await expect(page.getByText('The cookie jar is empty')).toBeVisible();
  await sendNew(page, `${server.url}/echo`);
  expect(server.received.at(-1)?.headers.cookie).toBeUndefined();
  await page.keyboard.press('Meta+w');
  await page.getByRole('button', { name: 'Undo' }).last().click();
  await expect(value(page, 'session')).toHaveValue('s-1');
  await expect(row(page, 'session').getByRole('checkbox', { name: /HttpOnly/ })).toBeChecked();
});

test("switching workspaces removes the undo of the old workspace's action", async ({
  openApp,
  bridge,
  server,
}) => {
  await bridge.call('workspace.create', { path: join(bridge.folder, 'khac'), name: 'Kho khác' });
  const page = await openApp();
  await sendNew(page, `${server.url}/login`);
  await openTool(page, 'Cookie jar');
  await page.getByRole('button', { name: 'Delete theme' }).click();
  await expect(page.getByRole('button', { name: 'Undo' })).toBeVisible();
  const switcher = page.getByRole('button', { name: /^Switch workspace, / });
  await switcher.click();
  await page.getByRole('combobox', { name: 'Find a workspace' }).fill('Kho khác');
  await page.keyboard.press('Enter');
  await expect(switcher).toHaveAccessibleName('Switch workspace, Kho khác is open');
  await expect(page.getByRole('button', { name: 'Undo' })).toHaveCount(0);
});

test('paste, add, import and export cookies', async ({ openApp, bridge }) => {
  const page = await openApp();
  await openTool(page, 'Cookie jar');
  await page.getByRole('button', { name: 'Add cookie' }).click();
  const dialog = page.getByRole('dialog');
  await dialog.getByRole('textbox', { name: 'Domain' }).fill('không phải tên miền');
  await dialog.getByRole('textbox', { name: 'Name', exact: true }).fill('sid');
  await dialog.getByRole('button', { name: 'Add', exact: true }).click();
  await expect(dialog.getByRole('textbox', { name: 'Domain' })).toHaveAttribute('aria-invalid');
  await dialog.getByRole('textbox', { name: 'Domain' }).fill('api.cua-hang.test');
  await dialog.getByRole('button', { name: 'Add', exact: true }).click();
  await expect(page.getByRole('region', { name: 'api.cua-hang.test' })).toBeVisible();

  await page.getByRole('button', { name: 'Paste…' }).click();
  await dialog.getByRole('textbox', { name: /Cookie or Set-Cookie header/ }).fill('a=1; b=hai');
  await dialog.getByRole('button', { name: 'Add', exact: true }).click();
  await expect(value(page, 'b')).toHaveValue('hai');

  const file = join(bridge.folder, 'cookies.txt');
  await page.getByRole('button', { name: 'Export…' }).click();
  await dialog.getByRole('textbox').fill(file);
  await page.keyboard.press('Enter');
  await expect(page.getByText('Exported 3 cookies')).toBeVisible();
  const text = await readFile(file, 'utf8');
  expect(text).toContain('api.cua-hang.test\tFALSE\t/\tFALSE\t0\tb\thai');

  await writeFile(file, `${text}\nhỏng\n.khac.test\tTRUE\t/\tTRUE\t0\tmoi\t1\n`);
  await page.getByRole('button', { name: 'Import…' }).click();
  await dialog.getByRole('textbox').fill(file);
  await page.keyboard.press('Enter');
  await expect(page.getByText('Added 4 cookies')).toBeVisible();
  await expect(page.getByText(/Skipped 1 line/)).toBeVisible();
  await page.getByRole('searchbox', { name: 'Search domains and cookie names' }).fill('MOI');
  await expect(page.getByRole('listbox', { name: 'Domain' }).getByRole('option')).toHaveCount(1);
});

test('from the response to exactly that domain in the store', async ({ openApp, server }) => {
  const page = await openApp();
  await openTool(page, 'Cookie jar');
  await sendNew(page, `${server.url}/login`);
  await page
    .getByRole('tab', { name: /^Cookies?/ })
    .filter({ visible: true })
    .last()
    .click();
  await page.getByRole('button', { name: 'Open the cookie jar for 127.0.0.1' }).click();
  await expect(value(page, 'session')).toHaveValue('s-1');
});
