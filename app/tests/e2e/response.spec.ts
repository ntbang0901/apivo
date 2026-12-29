import { readdir, readFile } from 'node:fs/promises';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import { blankBody, blankCollection, blankRequest } from '../../src/state/blank';
import { expect, test } from './app';
import { fillSample } from './sample';
import { startSelfSigned } from './secure';

const button = (page: Page, name: string) => page.getByRole('button', { name, exact: true });

async function sendNew(page: Page, url: string) {
  await page.keyboard.press('Meta+t');
  await expect(page.getByRole('combobox', { name: 'URL' })).toBeFocused();
  await page.keyboard.insertText(url);
  await page.keyboard.press('Meta+Enter');
}

test('a self-signed server: one button sends again', async ({ openApp, bridge }) => {
  const secure = await startSelfSigned(bridge.folder);
  const page = await openApp();
  await sendNew(page, secure.url);
  await expect(page.getByText('No response received')).toBeVisible();
  await button(page, 'Turn off certificate checks for this request and send again').click();
  await expect(page.getByText('200 OK')).toBeVisible();

  await button(page, 'Connection, certificate problem').click();
  const card = page.getByRole('dialog', { name: 'Connection' });
  await expect(card.getByText(/Self-signed/)).toBeVisible();
  await expect(card.getByText(/TLS/).first()).toBeVisible();
  secure.stop();
});

test('a missing variable can be declared at once and sent again', async ({ openApp, server }) => {
  const page = await openApp();
  await sendNew(page, `${server.url}/echo?ten={{ten_sach}}`);
  await button(page, 'Set ten_sach').click();
  await expect(page.getByRole('textbox', { name: /^Value in / })).toBeFocused();
  await page.keyboard.insertText('Số đỏ');
  await page.keyboard.press('Enter');
  await page.getByRole('button', { name: 'Send again' }).click();
  await expect.poll(() => server.received.at(-1)?.path).toBe(`/echo?ten=${encodeURI('Số đỏ')}`);
  await expect(button(page, 'Set ten_sach')).toHaveCount(0);
});

test('the status card works by keyboard alone and does not cover what it opens', async ({
  openApp,
  server,
}) => {
  const page = await openApp();
  await sendNew(page, `${server.url}/khong-co`);
  const status = page.getByRole('button', { name: /^404/ }).first();
  await expect(status).toBeVisible();
  await page.getByRole('button', { name: "This request's sends" }).focus();
  await page.keyboard.press('Tab');
  await expect(status).toBeFocused();
  const card = page.getByRole('dialog', { name: 'Status code' });
  await expect(card).toBeVisible();
  await page.keyboard.press('Tab');
  await expect(card.getByRole('button', { name: '404 Not Found' })).toBeFocused();
  await page.keyboard.press('Tab');
  await expect(card.getByRole('button', { name: 'Open Params' })).toBeFocused();
  await page.keyboard.press('Enter');
  await expect(card).toHaveCount(0);
  await expect(status).toBeFocused();
});

test('a missing token declared becomes usable without being in any file', async ({
  openApp,
  server,
  bridge,
}) => {
  const page = await openApp();
  await sendNew(page, `${server.url}/books?ma={{api_token}}`);
  await button(page, 'Set api_token').click();
  await expect(page.getByRole('checkbox', { name: 'Keep secret' })).toBeChecked();
  await page.keyboard.insertText('gia-tri-rat-kin');
  await page.keyboard.press('Enter');
  await page.getByRole('button', { name: 'Send again' }).click();
  await expect.poll(() => server.received.at(-1)?.path).toBe('/books?ma=gia-tri-rat-kin');

  const names = await readdir(bridge.folder, { recursive: true, withFileTypes: true });
  const files = names.filter((entry) => entry.isFile());
  expect(files.length).toBeGreaterThan(0);
  for (const { parentPath, name } of files) {
    const text = await readFile(join(parentPath, name), 'latin1');
    expect(text.includes('gia-tri-rat-kin'), name).toBe(false);
  }
});

test('a failed assertion leads to the script line, and headers can be searched', async ({
  openApp,
  workspace,
  server,
}) => {
  await fillSample(workspace, server.url);
  const page = await openApp();
  await page.getByRole('treeitem', { name: /API cửa hàng/ }).click();
  await page.getByRole('treeitem', { name: /Sách/ }).first().click();
  await page.getByRole('treeitem', { name: /Danh sách sách/ }).dblclick();
  await button(page, 'Send').click();
  await expect(page.getByText('200 OK')).toBeVisible();

  const response = page.getByRole('tablist', { name: 'Response sections' });
  await response.getByRole('tab', { name: /Headers/ }).click();
  await page.getByRole('searchbox', { name: 'Search headers' }).fill('B7F');
  await expect(page.getByText('x-request-id')).toBeVisible();
  await expect(page.getByText('content-type')).toHaveCount(0);

  await response.getByRole('tab', { name: /Test results/ }).click();
  await page.getByRole('radio', { name: 'Failed 1' }).click();
  await expect(page.getByText('Có ít nhất một cuốn')).toHaveCount(0);
  await expect(page.getByText('45000')).toBeVisible();
  await button(page, 'Danh sách sách, line 5').click();
  const script = page.getByRole('region', { name: 'Post-response' });
  await expect(script.locator('.cm-activeLine')).toContainText('Giá đầu tiên là 1');
  await expect(script.locator('.cm-content')).toBeFocused();
});

test('a 5,000 line console stays smooth and leaks no secret in URLs', async ({
  openApp,
  workspace,
  server,
  bridge,
}) => {
  const secret = 'chuoi-rat-kin-42';
  const khoa = { name: 'khoa', value: null, description: '', secret: true, enabled: true };
  const parent = await workspace.add({
    kind: 'collection',
    ...blankCollection('Kho'),
    variables: [khoa],
  });
  await workspace.call('variables.set', {
    scope: parent,
    name: 'khoa',
    value: secret,
    secret: true,
  });
  const afterResponse =
    "for (let i = 1; i <= 4990; i++) console.log('dòng', i, { i });\nconsole.log(pm.variables.get('khoa'));";
  const request = blankRequest({
    name: 'In nhiều',
    url: `${server.url}/books?token={{khoa}}`,
    scripts: { beforeRequest: '', afterResponse },
  });
  await workspace.add({ kind: 'request', ...request }, { parent });
  const page = await openApp();
  await page.getByRole('treeitem', { name: /Kho/ }).click();
  await page.getByRole('treeitem', { name: /In nhiều/ }).dblclick();
  await page.keyboard.press('Meta+Alt+j');
  await button(page, 'Send').click();
  await expect(page.getByText('200 OK')).toBeVisible();

  const log = page.getByRole('log', { name: 'Console' });
  await expect(log.getByText('4990', { exact: false }).first()).toBeVisible();
  expect(await log.locator('[data-entry]').count()).toBeLessThan(60);
  await expect(log).not.toContainText(secret);

  const search = page.getByRole('searchbox', { name: 'Search the console' });
  const startedAt = Date.now();
  await search.fill('dòng 2500');
  await expect(log.locator('[data-entry]')).toHaveCount(1);
  expect(Date.now() - startedAt).toBeLessThan(1000);

  await search.fill('');
  await page.getByRole('radio', { name: 'Network' }).last().click();
  await expect(log.getByText(/books\?token=/)).toBeVisible();
  await expect(log).not.toContainText(secret);
  const path = join(bridge.folder, 'console.txt');
  await button(page, 'Save the visible lines to a file…').click();
  await page.getByRole('textbox', { name: 'Full path' }).fill(path);
  await page.keyboard.press('Enter');
  await expect(page.getByText('Console saved')).toBeVisible();
  const saved = await readFile(path, 'utf8');
  expect(saved).toContain('/books?token=');
  expect(saved).not.toContain(secret);

  await log.getByRole('button', { name: 'Show value' }).click();
  await expect(log).toContainText(secret);
});

test('select part of a JSON and format exactly that part, undo restores', async ({
  openApp,
  workspace,
  server,
}) => {
  const parent = await workspace.add({ kind: 'collection', ...blankCollection('Kho') });
  const text = '{\n  "a":[1,2],\n  "b":{"tên":"Bưởi"}\n}';
  const body = { ...blankBody(), type: 'json' as const, text };
  const request = blankRequest({ name: 'Add', method: 'POST', url: server.url, body });
  await workspace.add({ kind: 'request', ...request }, { parent });
  const page = await openApp();
  await page.getByRole('treeitem', { name: /Kho/ }).click();
  await page.getByRole('treeitem', { name: /Add/ }).dblclick();
  await page.getByRole('tab', { name: 'Body' }).first().click();
  const editor = page.getByRole('region', { name: 'Body content' }).locator('.cm-content');
  await editor.click();
  await page.keyboard.press('Meta+ArrowDown');
  await page.keyboard.press('ArrowUp');
  await page.keyboard.press('Meta+ArrowRight');
  for (let i = 0; i < '{"tên":"Bưởi"}'.length; i++) await page.keyboard.press('Shift+ArrowLeft');

  await page.keyboard.press('Meta+b');
  await expect(editor).toContainText('"tên": "Bưởi"');
  const lines = async () => editor.locator('.cm-line').allTextContents();
  expect(await lines()).toEqual([
    '{',
    '  "a":[1,2],',
    '  "b":{',
    '      "tên": "Bưởi"',
    '  }',
    '}',
  ]);
  await page.keyboard.press('Meta+z');
  expect(await lines()).toEqual(text.split('\n'));
});

test('an XML body can be formatted', async ({ openApp, workspace, server }) => {
  const parent = await workspace.add({ kind: 'collection', ...blankCollection('Kho') });
  const body = { ...blankBody(), type: 'xml' as const, text: '<kho><sách tên="Bưởi"/></kho>' };
  const request = blankRequest({ name: 'Add', method: 'POST', url: server.url, body });
  await workspace.add({ kind: 'request', ...request }, { parent });
  const page = await openApp();
  await page.getByRole('treeitem', { name: /Kho/ }).click();
  await page.getByRole('treeitem', { name: /Add/ }).dblclick();
  await page.getByRole('tab', { name: 'Body' }).first().click();
  await button(page, 'Format').click();
  const lines = page.getByRole('region', { name: 'Body content' }).locator('.cm-line');
  await expect(lines).toHaveText(['<kho>', '  <sách tên="Bưởi"/>', '</kho>']);
});

test('save a value into an environment variable then clear the response; the undo key reverses each', async ({
  openApp,
  workspace,
  server,
}) => {
  const { local } = await fillSample(workspace, server.url);
  await workspace.call('state.set', { key: 'environment', value: local });
  const coupon = async () =>
    (await workspace.call('variables.visible', { environment: local })).find(
      ({ name }) => name === 'price',
    )?.value;
  const before = await coupon();
  const page = await openApp();
  await page.getByRole('treeitem', { name: /API cửa hàng/ }).click();
  await page.getByRole('treeitem', { name: /Sách/ }).first().click();
  await page.getByRole('treeitem', { name: /Danh sách sách/ }).dblclick();
  await page.keyboard.press('Meta+Enter');
  const pane = page.locator('[data-half="response"]').filter({ visible: true });
  await pane.getByText('"Số đỏ"').first().click();
  await pane.getByRole('button', { name: 'Save to variable' }).click();
  await page.getByRole('menuitem', { name: 'price', exact: true }).click();
  await expect(page.getByText('Saved to {{price}}')).toBeVisible();
  expect(await coupon()).toBe('Số đỏ');
  // Once the menu closes focus returns to the button that opened it.
  await expect(pane.getByRole('button', { name: 'Save to variable' })).toBeFocused();
  await page.keyboard.press('Meta+z');
  await expect.poll(coupon).toBe(before);

  await pane.getByRole('button', { name: 'More actions for the response' }).click();
  await page.getByRole('menuitem', { name: 'Clear this response' }).click();
  await expect(pane.getByRole('button', { name: /^200/ })).toHaveCount(0);
  // Showing the previous send at once would leave the just cleared content on screen.
  await expect(pane.getByRole('button', { name: /^Send \+ / })).toHaveCount(3);
  await expect(pane.getByText('Số đỏ')).toHaveCount(0);
  await page.keyboard.press('Meta+z');
  await expect(pane.getByRole('button', { name: /^200/ })).toBeVisible();
});

test('when the pressed button vanishes with the old content, focus stays in the response pane', async ({
  openApp,
  workspace,
  server,
}) => {
  const parent = await workspace.add({ kind: 'collection', ...blankCollection('Kho') });
  const request = blankRequest({
    name: 'Sách',
    url: `${server.url}/books`,
    scripts: { beforeRequest: '', afterResponse: "pm.visualizer.set('<h1>Trang</h1>', {});" },
  });
  await workspace.add({ kind: 'request', ...request }, { parent });
  const page = await openApp();
  await page.getByRole('treeitem', { name: /Kho/ }).click();
  await page.getByRole('treeitem', { name: /Sách/ }).dblclick();
  await page.keyboard.press('Meta+Enter');
  const pane = page.locator('[data-half="response"]').filter({ visible: true });
  const body = pane.getByRole('tab', { name: 'Body' });

  const draw = pane.getByRole('button', { name: 'Visualize' });
  await draw.focus();
  await page.keyboard.press('Enter');
  await expect(draw).toHaveAttribute('aria-pressed', 'true');
  await expect(draw).toBeFocused();
  await page.keyboard.press('Enter');
  await expect(draw).toHaveAttribute('aria-pressed', 'false');
  await expect(draw).toBeFocused();

  await pane.getByRole('button', { name: 'More actions for the response' }).focus();
  await page.keyboard.press('Enter');
  await page.getByRole('menuitem', { name: 'Clear this response' }).press('Enter');
  await expect(pane.getByRole('button', { name: 'Sends' })).toBeFocused();
  await page.keyboard.press('Meta+z');
  await expect(body).toBeFocused();

  // After reopening, the response comes back by itself and draws the pane again around the user.
  await page.reload();
  await pane.getByRole('button', { name: 'Sends' }).focus();
  await expect(body).toBeVisible();
  await expect(pane.locator(':focus')).toHaveCount(1);
});

test('across several round trips with long addresses every card fits and test names line up', async ({
  openApp,
  server,
  workspace,
}) => {
  const collection = await workspace.add({ kind: 'collection', ...blankCollection('Kho') });
  const to = encodeURIComponent(`/books?${'very-long-'.repeat(60)}`);
  const afterResponse = "pm.test('một', () => {}); pm.test('hai', () => { throw new Error('x') });";
  const request = blankRequest({
    name: 'Vòng',
    url: `${server.url}/go?to=${to}`,
    scripts: { beforeRequest: '', afterResponse },
  });
  await workspace.add({ kind: 'request', ...request }, { parent: collection });
  const page = await openApp();
  await page.getByRole('treeitem', { name: /Kho/ }).click();
  await page.getByRole('treeitem', { name: /Vòng/ }).dblclick();
  await page.keyboard.press('Meta+Enter');
  const pane = page.locator('[data-half="response"]');
  await expect(pane.getByRole('button', { name: /^200/ })).toBeVisible();
  for (const name of [/^200/, /^Time/, /^Size/, /^Connection/]) {
    await pane.getByRole('button', { name }).click();
    const card = page.getByRole('dialog');
    await expect(card).toBeVisible();
    const over = await card.evaluate((one) => one.scrollWidth - one.clientWidth);
    expect(over, `card ${name} overflows sideways`).toBe(0);
    await page.keyboard.press('Escape');
    await expect(card).toHaveCount(0);
  }
  await pane.getByRole('tab', { name: /Test results/ }).click();
  const starts = async (text: string) =>
    (await pane.getByText(text, { exact: true }).boundingBox())?.x;
  expect(await starts('một')).toBe(await starts('hai'));
});
