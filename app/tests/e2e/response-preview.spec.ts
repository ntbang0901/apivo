import type { Page } from '@playwright/test';
import { expect, test } from './app';

const body = (page: Page) =>
  page.getByRole('textbox', { name: 'Response body' }).filter({ visible: true });

/** `arrives`: a very large response only has a status code once fully received, and that does take long. */
async function get(page: Page, url: string, arrives = 5000) {
  await page.keyboard.press('Meta+t');
  await expect(page.getByRole('combobox', { name: 'URL' }).filter({ visible: true })).toBeFocused();
  await page.keyboard.type(url);
  await page.keyboard.press('Enter');
  const status = page.getByText('200 OK').filter({ visible: true });
  await expect(status).toBeVisible({ timeout: arrives });
}

/** Chooses how to read the body in the menu at the first pill of the second row. */
async function readAs(page: Page, name: string) {
  await page
    .getByRole('button', { name: /^(JSON|XML|HTML|Server-Sent Events|Plain text)/ })
    .click();
  await page.getByRole('menuitem', { name, exact: true }).click();
}

test('CSV shows as a table: sort, filter, scroll to the last row and open a cell', async ({
  openApp,
  server,
}) => {
  const page = await openApp();
  await get(page, `${server.url}/orders.csv?rows=100000`);
  const table = page.getByRole('grid', { name: 'Table' });
  await expect(table.getByRole('columnheader')).toHaveText(['mã', 'khách', 'tiền', 'trạng thái']);
  await expect(page.getByText('100,000 rows')).toBeVisible();
  await expect(table.getByRole('gridcell', { name: 'Trần "Tí" Văn' }).first()).toBeVisible();

  await table.getByRole('button', { name: 'tiền' }).click();
  await table.getByRole('button', { name: 'tiền' }).click();
  await expect(table.getByRole('gridcell').nth(2)).toHaveText('899000');
  await expect(table.getByRole('columnheader', { name: 'tiền' })).toHaveAttribute(
    'aria-sort',
    'descending',
  );

  await page.getByRole('searchbox', { name: 'Filter rows' }).fill('DH99999');
  await expect(page.getByText('1 of 100,000 rows')).toBeVisible();
  await page.getByRole('searchbox', { name: 'Filter rows' }).fill('');
  await expect(page.getByText('100,000 rows', { exact: true })).toBeVisible();
  await table.getByRole('button', { name: 'tiền' }).click();
  await table.getByRole('gridcell').first().click();
  await page.keyboard.press('End');
  await expect(table.getByRole('gridcell', { name: 'DH100000' })).toBeVisible();
  await page.keyboard.press('ArrowRight');
  await page.keyboard.press('Enter');
  await expect(page.getByRole('dialog', { name: 'khách' })).toContainText('🦗');
});

test('JSON with a list of objects can be viewed as a table', async ({ openApp, server }) => {
  const page = await openApp();
  await get(page, `${server.url}/books`);
  await page.getByRole('button', { name: 'Table' }).click();
  const table = page.getByRole('grid', { name: 'Table' });
  await expect(table.getByRole('columnheader', { name: 'author' })).toBeVisible();
  await table
    .getByRole('gridcell', { name: /Tô Hoài/ })
    .first()
    .dblclick();
  const dialog = page.getByRole('dialog', { name: 'author' });
  await expect(dialog.getByText('"Tô Hoài"')).toBeVisible();
});

test('server-sent events show as a list, filtered by type, with details', async ({
  openApp,
  server,
}) => {
  const page = await openApp();
  await get(page, `${server.url}/events`);
  const list = page.getByRole('listbox', { name: 'Events' });
  await expect(list.getByRole('option')).toHaveCount(5);
  await list.getByRole('option', { name: /price/ }).click();
  const detail = page.getByRole('region', { name: 'Event details' });
  await expect(detail).toContainText('id: 3');
  await expect(detail).toContainText('Số đỏ');

  await page.getByRole('searchbox', { name: 'Search events' }).fill('chào');
  await expect(page.getByText('1 of 5 events')).toBeVisible();
  await readAs(page, 'Raw');
  await expect(body(page)).toContainText('data: dòng hai');
});

test('SVG images are only drawn, HTML pages run no scripts', async ({ openApp, server }) => {
  const page = await openApp();
  await get(page, `${server.url}/logo.svg`);
  await expect(body(page)).toContainText('<circle');
  await page.getByRole('button', { name: 'Preview', exact: true }).click();
  await expect(page.getByText('120 × 80 px')).toBeVisible();

  await get(page, `${server.url}/site`);
  await expect(body(page)).toContainText('    <li class="book">Số đỏ</li>');
  await page
    .getByRole('button', { name: 'Preview', exact: true })
    .filter({ visible: true })
    .click();
  const frame = page.frameLocator('iframe[title="Page returned by the server"]');
  await expect(frame.getByRole('heading', { name: 'Cửa hàng sách' })).toBeVisible();
  expect(await page.evaluate(() => 'hacked' in window)).toBe(false);
});

test('non-text content shows byte by byte, MsgPack reads like JSON', async ({
  openApp,
  server,
}) => {
  const page = await openApp();
  await get(page, `${server.url}/bytes`);
  const bytes = page.getByRole('region', { name: 'Bytes of the body' });
  await expect(bytes).toContainText('00000000');
  await bytes.focus();
  await page.keyboard.press('End');
  await expect(bytes).toContainText('000ffff0');

  await get(page, `${server.url}/msgpack`);
  await expect(body(page)).toHaveText(/\{\s*"id": 42,\s*"ok": true\s*\}/);
});

test('tables and events work by keyboard, and a header-only CSV says there are no rows', async ({
  openApp,
  server,
}) => {
  const page = await openApp();
  await get(page, `${server.url}/orders.csv?rows=5000`);
  const grid = page.getByRole('grid', { name: 'Table' });
  await grid.focus();
  await page.keyboard.press('End');
  // On opening, the page holding the last lines may not have arrived.
  await page.keyboard.press('Enter');
  await expect(page.getByRole('dialog', { name: 'mã' }).getByText('DH5000')).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(grid).toBeFocused();
  await expect(page.getByRole('gridcell', { selected: true })).toHaveText('DH5000');
  // Tests must not overwrite the clipboard of whoever is using the machine.
  const copied = await page.evaluateHandle(() => {
    const texts: string[] = [];
    navigator.clipboard.writeText = async (text) => void texts.push(text);
    return texts;
  });
  await page.keyboard.press('Meta+Shift+c');
  await expect.poll(() => copied.jsonValue()).toEqual([expect.stringMatching(/^DH5000\t/)]);

  await get(page, `${server.url}/events`);
  await page.getByRole('listbox', { name: 'Events' }).filter({ visible: true }).focus();
  await page.keyboard.press('End');
  await expect(page.getByRole('region', { name: 'Event details' })).toContainText('[DONE]');
  await page.keyboard.press('Home');
  await expect(page.getByRole('region', { name: 'Event details' })).toContainText('Xin');

  await get(page, `${server.url}/empty.csv`);
  await expect(page.getByText('This table has no rows')).toBeVisible();
});
