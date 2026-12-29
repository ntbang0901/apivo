import { readFile } from 'node:fs/promises';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import { blankField, blankRequest } from '../../src/state/blank';
import { expect, test } from './app';
import { fillSample } from './sample';

const body = (page: Page) =>
  page.getByRole('textbox', { name: 'Response body' }).filter({ visible: true });
const address = (page: Page) =>
  page.getByRole('combobox', { name: 'URL' }).filter({ visible: true });
const menuItem = (page: Page, name: string) => page.getByRole('menuitem', { name, exact: true });

/** Opens a new request, sends to this address and waits for a result. */
async function get(page: Page, url: string) {
  await page.keyboard.press('Meta+t');
  await expect(address(page)).toBeFocused();
  await page.keyboard.type(url);
  await page.keyboard.press('Enter');
  await expect(page.getByText('200 OK').filter({ visible: true })).toBeVisible();
}

test('find text across the whole body, including parts not scrolled to', async ({
  openApp,
  server,
}) => {
  const page = await openApp();
  await get(page, `${server.url}/books`);
  await body(page).click();
  await page.keyboard.press('Meta+ArrowUp');
  await page.keyboard.press('Meta+f');
  const find = page.getByRole('search', { name: 'Search the body' });
  await expect(find.getByRole('textbox')).toBeFocused();

  await page.keyboard.type('dế mèn');
  await expect(find.getByRole('status')).toHaveText('1/6');
  await page.keyboard.press('Enter');
  await expect(find.getByRole('status')).toHaveText('2/6');
  await page.keyboard.press('Shift+Enter');
  await page.keyboard.press('Shift+Enter');
  await expect(find.getByRole('status')).toHaveText('6/6');
  await expect(body(page).getByText('"id": 1020')).toBeInViewport();

  await find.getByRole('button', { name: 'Match case' }).click();
  await expect(find.getByRole('status')).toHaveText('No results');
  await find.getByRole('button', { name: 'Regular expression' }).click();
  await find.getByRole('textbox').fill('"id": 10(0');
  await expect(find.getByRole('status')).toHaveText('Invalid expression');
  await expect(find.getByRole('alert')).toHaveText('Invalid regular expression');
  await find.getByRole('textbox').fill('"id": 10[01]\\d');
  await expect(find.getByRole('status')).toHaveText('1/20');

  await page.keyboard.press('Escape');
  await expect(find).toBeHidden();
  await expect(body(page)).toBeFocused();
});

test('filter by JSONPath with suggestions, switch to jq, a bad expression keeps the old result, then clear the filter', async ({
  openApp,
  server,
}) => {
  const page = await openApp();
  await get(page, `${server.url}/books`);
  await body(page).click();
  await page.keyboard.press('Meta+Alt+f');
  const bar = page.getByRole('search', { name: 'Filter the body' });
  const input = bar.getByRole('combobox');
  await expect(input).toBeFocused();

  await page.keyboard.type('$.it');
  await expect(page.getByRole('option', { name: 'items' })).toBeVisible();
  await page.keyboard.press('Tab');
  await expect(input).toHaveValue('$.items');
  await page.keyboard.type('[?@.price > 76000].ti');
  await expect(page.getByRole('option')).toHaveText(['title']);
  await page.keyboard.press('Tab');
  await page.keyboard.press('Enter');
  await expect(bar.getByRole('status')).toHaveText('3 results');
  await expect(body(page)).toHaveText(/^\[\s*"Số đỏ",\s*"Tắt đèn",\s*"Chí Phèo"\s*\]$/);

  await input.fill('.items | map(.price) | add');
  await expect(bar.getByRole('radio', { name: 'jq' })).toBeChecked();
  await page.keyboard.press('Enter');
  await expect(body(page)).toHaveText('1494000');

  await input.fill('.items | nope(');
  await page.keyboard.press('Enter');
  await expect(page.getByRole('alert')).toBeVisible();
  await expect(body(page)).toHaveText('1494000');

  await bar.getByRole('button', { name: 'Clear filter' }).click();
  await expect(body(page)).toContainText('"total": 24');
  await bar.getByRole('button', { name: 'Recent expressions' }).click();
  await page.getByRole('menuitem', { name: /map\(\.price\)/ }).click();
  await expect(body(page)).toHaveText('1494000');
});

test('XPath filters XML with a default namespace and HTML pages', async ({ openApp, server }) => {
  const page = await openApp();
  await get(page, `${server.url}/feed.xml`);
  await expect(body(page)).toContainText('<price>45000</price>');
  await body(page).click();
  await page.keyboard.press('Meta+Alt+f');
  await page.getByRole('combobox', { name: 'XPath' }).fill('//entry[price > 50000]/title/text()');
  await page.keyboard.press('Enter');
  await expect(body(page)).toHaveText('Tắt đèn');

  await get(page, `${server.url}/site`);
  await expect(body(page)).toContainText('Số đỏ');
  await page.keyboard.press('Meta+Alt+f');
  const input = page.getByRole('combobox', { name: 'XPath' }).filter({ visible: true });
  await input.fill('//li[@class="book"]/text()');
  await page.keyboard.press('Enter');
  await expect(body(page)).toHaveText('Số đỏTắt đèn');
});

test('store a value into a secret variable then use it in another request', async ({
  openApp,
  workspace,
  server,
}) => {
  const { collection } = await fillSample(workspace, server.url);
  await workspace.add(
    {
      kind: 'request',
      ...blankRequest({
        name: 'Dùng token',
        url: `${server.url}/echo`,
        headers: [blankField({ name: 'X-Token', value: '{{session_token}}' })],
      }),
    },
    { parent: collection },
  );
  const page = await openApp();
  await get(page, `${server.url}/login`);
  await body(page).getByText('"abc123"').click();
  await expect(page.getByText('$.token', { exact: true })).toBeVisible();
  await body(page).getByText('"abc123"').click({ button: 'right' });
  await menuItem(page, 'Save to variable…').click();
  const dialog = page.getByRole('dialog', { name: 'Save to variable' });
  await expect(dialog.getByRole('switch', { name: 'Secret' })).toBeChecked();
  await dialog.getByRole('textbox', { name: 'Variable name' }).fill('session_token');
  await dialog.getByRole('combobox', { name: 'Save in' }).click();
  await page.getByRole('option', { name: 'Globals' }).click();
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(dialog).toBeHidden();

  await page.getByRole('treeitem', { name: /API cửa hàng/ }).click();
  await page.getByRole('treeitem', { name: /Dùng token/ }).dblclick();
  await page.getByRole('button', { name: 'Send', exact: true }).filter({ visible: true }).click();
  await expect
    .poll(() => server.received.at(-1)?.headers['x-token'], {
      message: 'the server receives the token',
    })
    .toBe('abc123');
});

test('open a link as a new request: headers go along only when wanted and on the same server', async ({
  openApp,
  bridge,
  workspace,
  server,
}) => {
  const settings = await bridge.call('settings.get', {});
  await bridge.call('settings.set', {
    settings: { ...settings, response: { ...settings.response, keepLinkHeaders: true } },
  });
  const { collection } = await fillSample(workspace, server.url);
  await workspace.add(
    {
      kind: 'request',
      ...blankRequest({
        name: 'Có link',
        url: '{{host}}/links',
        headers: [blankField({ name: 'X-Trace', value: 'thu-1' })],
        auth: { type: 'noauth' },
      }),
    },
    { parent: collection },
  );
  const page = await openApp();
  await page.getByRole('treeitem', { name: /API cửa hàng/ }).click();
  await page.getByRole('treeitem', { name: /Có link/ }).dblclick();
  await page.getByRole('button', { name: 'Send', exact: true }).click();
  await body(page)
    .getByText(`${server.url}/echo?page=2`)
    .click({ modifiers: ['Meta'] });
  await expect(address(page)).toHaveText(`${server.url}/echo?page=2`);
  await page.keyboard.press('Meta+Enter');
  await expect(body(page)).toContainText('"x-trace": "thu-1"');
  await expect(body(page)).toContainText('"x-client": "s1post"');

  await page.getByRole('tab', { name: /Có link/ }).click();
  await body(page).getByText('localhost').click({ button: 'right' });
  await menuItem(page, 'Open link as a new request').click();
  await expect(address(page)).toHaveText('http://localhost:1/x?a=1&b=2');
  await expect(page.getByText('This link points to another server')).toBeVisible();
  await page
    .getByRole('tab', { name: /^Headers/ })
    .filter({ visible: true })
    .first()
    .click();
  await expect(page.getByText('thu-1').filter({ visible: true })).toHaveCount(0);
  await expect(page.getByRole('checkbox', { name: /X-Client/ })).not.toBeChecked();
});

test('add a check row from a value, runs at once and can be undone', async ({
  openApp,
  server,
}) => {
  const page = await openApp();
  await get(page, `${server.url}/books`);
  await body(page).getByText('"id": 1001').getByText('1001').click();
  await page.getByRole('button', { name: 'Actions at the cursor' }).click();
  await menuItem(page, 'Check this value').click();
  await expect(page.getByText('Added 1 row to the Checks table')).toBeVisible();
  await expect(page.getByRole('menu')).toHaveCount(0);
  await page.keyboard.press('Meta+Enter');
  const response = page.getByRole('tablist', { name: 'Response sections' });
  await response.getByRole('tab', { name: /^Test results/ }).click();
  await expect(page.getByText('$.items[1].id equals 1001')).toBeVisible();

  await page.getByRole('button', { name: 'Undo' }).click();
  await page.keyboard.press('Meta+Enter');
  await expect(response.getByRole('tab', { name: 'Test results', exact: true })).toBeVisible();
});

test('save to file: raw body, filtered view and the whole response with headers', async ({
  openApp,
  bridge,
  server,
}) => {
  const page = await openApp();
  await get(page, `${server.url}/report`);
  const save = async (entry: string, name: string, path: string) => {
    await page.getByRole('button', { name: 'Save body to a file…' }).click();
    await menuItem(page, entry).click();
    const input = page.getByRole('dialog', { name: 'Save response' }).getByRole('textbox');
    await expect(input).toHaveValue(name);
    await input.fill(path);
    await page.keyboard.press('Enter');
    await expect(page.getByText(path)).toBeVisible();
    await page.getByRole('button', { name: 'Close', exact: true }).click();
    return readFile(path, 'utf8');
  };
  const at = (name: string) => join(bridge.folder, name);
  expect(await save('Raw body…', 'báo cáo.json', at('goc.json'))).toBe('{"total":3}');
  expect(await save('Formatted body…', 'báo cáo.json', at('dep.json'))).toBe(
    '{\n    "total": 3\n}',
  );
  const whole = await save('Whole response with headers…', 'báo cáo.http', at('ca.http'));
  expect(whole).toMatch(/^HTTP\/1\.1 200 OK\r\n[\s\S]*content-type: application\/json/i);
  expect(whole.endsWith('\r\n\r\n{"total":3}')).toBe(true);

  await page.keyboard.press('Meta+Alt+f');
  await page.getByRole('combobox', { name: 'Filter expression' }).fill('$.total');
  await page.keyboard.press('Enter');
  await expect(body(page)).toHaveText('3');
  expect(await save('Filtered result…', 'báo cáo-loc.json', at('loc.json'))).toBe('3');
});

test('Windows-1258 text reads as proper Vietnamese, the encoding can be changed and is remembered', async ({
  openApp,
  server,
}) => {
  const page = await openApp();
  await get(page, `${server.url}/legacy`);
  await expect(body(page)).toHaveText('Tiếng Việt: Số đỏ');
  await page.getByRole('button', { name: /Plain text · windows-1258/ }).click();
  await menuItem(page, 'Character encoding').click();
  await page.getByRole('menuitem', { name: 'windows-1252' }).click();
  await expect(body(page)).toHaveText('TiêìngViêòt: Sôì ðoÒ'.replace('ng', 'ng '));
  await page.keyboard.press('Escape');
  await page.keyboard.press('Meta+Enter');
  await expect(page.getByRole('button', { name: /windows-1252/ })).toBeVisible();
});

test('resending with the find box open keeps focus in the address bar; the box you call takes focus', async ({
  openApp,
  server,
}) => {
  const page = await openApp();
  await get(page, `${server.url}/books`);
  await body(page).click();
  await page.keyboard.press('Meta+f');
  await page.keyboard.type('dế mèn');
  await page.keyboard.press('Meta+Alt+f');
  const filter = page.getByRole('combobox', { name: 'Filter expression' });
  await expect(filter).toBeFocused();
  await page.keyboard.type('$.items');
  await page.keyboard.press('Meta+f');
  await expect(page.getByRole('textbox', { name: 'Text to find' })).toBeFocused();

  await address(page).click();
  await page.keyboard.press('End');
  await page.keyboard.type('?page=2');
  const before = server.received.length;
  await page.keyboard.press('Enter');
  await expect.poll(() => server.received.length).toBe(before + 1);
  await expect(
    page.getByRole('search', { name: 'Search the body' }).getByRole('status'),
  ).toHaveText(/^\d+\/\d+$/);
  await expect(address(page)).toBeFocused();
});

test('by keyboard alone you can still open links and act on the value under the cursor', async ({
  openApp,
  server,
}) => {
  const page = await openApp();
  await get(page, `${server.url}/links`);
  await body(page).focus();
  await page.keyboard.press('Meta+ArrowUp');
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('End');
  await page.keyboard.press('ArrowLeft');
  await page.keyboard.press('ArrowLeft');
  await expect(page.getByText('$.next', { exact: true })).toBeVisible();
  const actions = page.getByRole('button', { name: 'Actions at the cursor' });
  await actions.focus();
  await page.keyboard.press('Enter');
  await expect(menuItem(page, 'Save to variable…')).toBeVisible();
  await menuItem(page, 'Open link as a new request').focus();
  await page.keyboard.press('Enter');
  await expect(address(page)).toHaveText(`${server.url}/echo?page=2`);
});

test('a value with no path can be copied and saved, while path actions do not appear', async ({
  openApp,
  server,
}) => {
  const page = await openApp();
  await get(page, `${server.url}/log.ndjson`);
  const check = async () => {
    await page.getByRole('button', { name: 'Actions at the cursor' }).click();
    await expect(menuItem(page, 'Copy value')).toBeVisible();
    await expect(menuItem(page, 'Save to variable…')).toBeVisible();
    for (const name of [
      'Copy path',
      'Filter by this path',
      'Check this value',
      'Check this field is always there',
    ]) {
      await expect(menuItem(page, name)).toBeHidden();
    }
    await page.keyboard.press('Escape');
  };
  await body(page).getByText('false').click();
  await check();
  await page.getByRole('button', { name: 'Filter the body' }).click();
  await page.keyboard.type('select(.ok) | .id');
  await page.keyboard.press('Enter');
  await expect(page.getByText('1 result')).toBeVisible();
  await body(page).click();
  await check();
});

test('a small window with both filter and find boxes overflows no button and the text stays readable', async ({
  openApp,
  server,
}) => {
  const page = await openApp();
  await page.setViewportSize({ width: 800, height: 540 });
  await get(page, `${server.url}/books`);
  await page.getByRole('button', { name: 'Search the body' }).click();
  await page.getByRole('button', { name: 'Filter the body' }).click();
  await page.keyboard.type('$.items[*].id');
  await page.keyboard.press('Enter');
  const filter = page.getByRole('search', { name: 'Filter the body' });
  await expect(filter.getByRole('button', { name: 'Clear filter' })).toBeVisible();
  const isWithin = await filter.evaluate((bar) => bar.scrollWidth <= bar.clientWidth);
  expect(isWithin).toBe(true);
  const shown = await page.getByRole('region', { name: 'Response body' }).boundingBox();
  expect(shown?.height).toBeGreaterThan(80);
});
