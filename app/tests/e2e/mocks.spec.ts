import { execFile } from 'node:child_process';
import { readdir, readFile } from 'node:fs/promises';
import { join } from 'node:path';
import type { APIRequestContext, Page } from '@playwright/test';
import { blankCollection, blankEnvironment, blankField, blankRequest } from '../../src/state/blank';
import { exampleOf } from '../examples';
import { expect, type TestWorkspace, test } from './app';
import { commandLine } from './bridge';

const shown = { visible: true } as const;
const tree = (page: Page, name: string | RegExp) => page.getByRole('treeitem', { name });
const button = (page: Page, name: string | RegExp) =>
  page.getByRole('button', { name, exact: typeof name === 'string' }).filter(shown);
const tabOf = (page: Page, name: string | RegExp) => page.getByRole('tab', { name }).filter(shown);

const answer = (id: string, status: number, body: string, name: string) =>
  exampleOf(id, {
    name,
    response: {
      status,
      reason: '',
      headers: [blankField({ name: 'Content-Type', value: 'application/json' })],
      body,
      base64: false,
      cut: false,
      language: 'json',
    },
  });

/** Collection "Đơn hàng": one request with two examples, the real address in variable baseUrl. */
async function orders({ add }: TestWorkspace, url: string) {
  const collection = await add({
    kind: 'collection',
    ...blankCollection('Đơn hàng'),
    variables: [{ name: 'baseUrl', value: url, description: '', secret: false, enabled: true }],
  });
  const request = {
    ...blankRequest({ name: 'Xem đơn', url: '{{baseUrl}}/orders/1' }),
    examples: [
      answer('co-hang', 200, '{"trangThai":"còn hàng"}', 'Còn hàng'),
      answer('het-hang', 409, '{"trangThai":"hết hàng"}', 'Hết hàng'),
    ],
  };
  const id = await add({ kind: 'request', ...request }, { parent: collection });
  return { collection, request: id };
}

/** The URL showing on the mock page. */
const urlOn = (page: Page) =>
  page
    .locator('code')
    .filter({ hasText: /^http:\/\/localhost:\d+$/ })
    .filter(shown)
    .first();

/** Builds a mock from the collection menu, then reads the URL showing on the page. */
async function build(page: Page, collection: string): Promise<string> {
  await tree(page, collection).first().click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Build mock', exact: true }).click();
  await expect(page.getByText('Running', { exact: true }).filter(shown).first()).toBeVisible();
  return (await urlOn(page).innerText()).trim();
}

const statusOf = async (request: APIRequestContext, url: string, headers = {}) =>
  (await request.get(url, { headers, maxRedirects: 0 })).status();

test('from a collection to a callable URL; editing an example and saving changes the mock, a wrong path suggests the closest', async ({
  openApp,
  workspace,
  server,
  request,
}) => {
  await orders(workspace, server.url);
  const page = await openApp();
  const url = await build(page, 'Đơn hàng');

  const first = await request.get(`${url}/orders/1`);
  expect(await first.json()).toEqual({ trangThai: 'còn hàng' });
  expect(first.headers()['x-s1post-mock']).toBeTruthy();
  expect(await statusOf(request, `${url}/orders/1`, { 'x-mock-response-code': '409' })).toBe(409);

  await tree(page, 'Đơn hàng').first().click();
  await tree(page, /Xem đơn/)
    .first()
    .click();
  await page.keyboard.press('ArrowRight');
  await tree(page, /Còn hàng/).dblclick();
  const body = page.getByRole('textbox', { name: 'Response body of the example' }).filter(shown);
  await body.fill('{"trangThai":"giao trong ngày"}');
  // Unsaved edits have not changed the mock, and the mock page must say so.
  await tabOf(page, /Đơn hàng/)
    .last()
    .click();
  const unsaved = page.getByText(/^Unsaved changes in .*Xem đơn/);
  await expect(unsaved).toBeVisible();
  expect(await (await request.get(`${url}/orders/1`)).json()).toEqual({ trangThai: 'còn hàng' });
  await button(page, 'Save').last().click();
  await expect(unsaved).toBeHidden();
  await expect
    .poll(async () => (await request.get(`${url}/orders/1`)).json())
    .toEqual({ trangThai: 'giao trong ngày' });

  expect(await statusOf(request, `${url}/orders/1/items`)).toBe(404);
  await tabOf(page, /Đơn hàng/)
    .last()
    .click();
  await page.getByRole('tab', { name: /^Log/ }).click();
  const line = page.getByRole('option', { name: /\/orders\/1\/items/ });
  await line.click();
  await expect(page.getByText(/Closest is/).first()).toBeVisible();
  // The selected row needs a different background, or the details on the right could be any call's.
  await expect(line).not.toHaveCSS('background-color', 'rgba(0, 0, 0, 0)');
  await button(page, 'Save as example').click();
  await expect.poll(() => statusOf(request, `${url}/orders/1/items`)).toBe(200);
});

test('a scenario pins examples, switches while running, and fails only the first few times', async ({
  openApp,
  workspace,
  server,
  request,
}) => {
  await orders(workspace, server.url);
  const page = await openApp();
  const url = await build(page, 'Đơn hàng');

  await page.getByRole('tab', { name: /^Scenario/ }).click();
  await button(page, 'Add scenario').click();
  await page.getByRole('textbox', { name: 'Scenario name' }).fill('Hết hàng');
  await button(page, 'Add').click();
  await expect(page.getByRole('heading', { name: 'het-hang' })).toBeVisible();
  await button(page, 'Use now').click();
  await page.getByRole('tab', { name: /^Endpoints/ }).click();
  await page.getByRole('combobox', { name: 'Example returned by Xem đơn' }).click();
  await page.getByRole('option', { name: '409 · Hết hàng' }).click();
  await page.keyboard.press('Meta+s');
  await expect.poll(() => statusOf(request, `${url}/orders/1`)).toBe(409);

  await page.getByRole('combobox', { name: 'Active scenario' }).click();
  await page.getByRole('option', { name: 'default' }).click();
  await expect.poll(() => statusOf(request, `${url}/orders/1`)).toBe(200);

  await page.getByRole('tab', { name: /^Scenario/ }).click();
  await page.getByRole('button', { name: /^default/ }).click();
  await page
    .getByRole('spinbutton', { name: 'Fail only the first few calls' })
    .or(page.getByRole('textbox', { name: 'Fail only the first few calls' }))
    .fill('2');
  await page.keyboard.press('Tab');
  await page.keyboard.press('Meta+s');
  await expect(button(page, 'Stop')).toBeVisible();
  // Counts again from the start with a new run.
  await button(page, 'Stop').click();
  await button(page, 'Run').click();
  await page.getByRole('menuitem', { name: 'Run on this machine' }).click();
  await expect(button(page, 'Stop')).toBeVisible();
  // A new run's port may differ when the old one is busy.
  const again = (await urlOn(page).innerText()).trim();
  const statuses = [];
  for (let turn = 0; turn < 3; turn += 1) {
    statuses.push(await statusOf(request, `${again}/orders/1`));
  }
  expect(statuses).toEqual([503, 503, 200]);
});

test('an environment pointing at the mock keeps the old values, and the response says the mock answered', async ({
  openApp,
  workspace,
  server,
}) => {
  const { request: id } = await orders(workspace, server.url);
  const environment = await workspace.add({
    kind: 'environment',
    ...blankEnvironment('Chạy thử'),
    variables: [
      { name: 'baseUrl', value: server.url, description: '', secret: false, enabled: true },
    ],
  });
  await workspace.call('state.set', { key: 'environment', value: environment });
  const page = await openApp();
  await build(page, 'Đơn hàng');
  await page.getByRole('tab', { name: 'Settings', exact: true }).filter(shown).click();
  await button(page, 'Create an environment pointing at the mock').click();
  await expect(page.getByText(/Now using environment “Đơn hàng \(mock\)”/)).toBeVisible();

  await tree(page, 'Đơn hàng').first().click();
  await tree(page, /Xem đơn/)
    .first()
    .click();
  await page.keyboard.press('Meta+Enter');
  await expect(page.getByText('200 OK', { exact: true }).filter(shown)).toBeVisible();
  await page.getByRole('tab', { name: 'Mock', exact: true }).filter(shown).click();
  await expect(page.getByText('Còn hàng', { exact: true }).filter(shown).last()).toBeVisible();
  expect(server.received).toHaveLength(0);
  expect(id).toBeTruthy();
  const kept = await workspace.call('item.read', { id: environment });
  expect(JSON.stringify(kept)).toContain(server.url);
});

test('running a collection against a mock never calls the real server, and the command line agrees', async ({
  openApp,
  workspace,
  server,
  bridge,
}) => {
  await orders(workspace, server.url);
  const page = await openApp();
  await build(page, 'Đơn hàng');
  await tree(page, 'Đơn hàng').first().click({ button: 'right' });
  await page.getByRole('menuitem', { name: /^Run/ }).first().click();
  await page.getByRole('combobox', { name: '{{baseUrl}}' }).click();
  await page.getByRole('option', { name: 'Mock Đơn hàng' }).click();
  await button(page, /^Run 1 request/).click();
  await page
    .getByRole('option', { name: /Xem đơn/ })
    .first()
    .click();
  await page.getByRole('tab', { name: 'Mock', exact: true }).filter(shown).click();
  await expect(page.getByText('Còn hàng', { exact: true }).filter(shown).last()).toBeVisible();
  expect(server.received).toHaveLength(0);

  const { code, output } = await new Promise<{ code: unknown; output: string }>((done) => {
    execFile(
      commandLine,
      ['run', 'collections/don-hang', '--use-mock', '{{baseUrl}} Đơn hàng'],
      { cwd: workspace.path, env: { ...process.env, HOME: join(bridge.folder, 'nha') } },
      (error, stdout, stderr) => done({ code: error?.code ?? 0, output: stdout + stderr }),
    );
  });
  expect(code, output).toBe(0);
  expect(server.received).toHaveLength(0);
});

test('a web page at another address can read the mock, even when the example was saved from a real server', async ({
  openApp,
  workspace,
  server,
  context,
}) => {
  const { request: id } = await orders(workspace, server.url);
  const view = await workspace.call('item.read', { id });
  const saved = answer('co-hang', 200, '{"trangThai":"còn hàng"}', 'Còn hàng');
  saved.response.headers.push(
    blankField({ name: 'Access-Control-Allow-Origin', value: 'https://that.example' }),
    blankField({ name: 'X-Total', value: '7' }),
  );
  await workspace.call('item.save', {
    id,
    doc: { ...view.doc, examples: [saved] } as typeof view.doc,
    revision: view.revision,
  });
  const page = await openApp();
  const url = await build(page, 'Đơn hàng');

  const site = await context.newPage();
  await site.goto(`${server.url}/books`);
  const read = await site.evaluate(async (address) => {
    const response = await fetch(address, {
      credentials: 'include',
      headers: { 'X-Plan': 'pro' },
    });
    return {
      body: await response.text(),
      total: response.headers.get('x-total'),
      mark: response.headers.get('x-s1post-mock'),
    };
  }, `${url}/orders/1`);
  expect(read.body).toContain('còn hàng');
  expect(read.total).toBe('7');
  expect(read.mark).toMatch(/^\d+-\d+$/);
});

/** All text in the files of a folder, SQLite included. */
async function everything(folder: string): Promise<string> {
  const entries = await readdir(folder, { recursive: true, withFileTypes: true });
  const files = entries.filter((entry) => entry.isFile());
  const texts = files.map((entry) =>
    readFile(join(entry.parentPath, entry.name), 'latin1').catch(() => ''),
  );
  return (await Promise.all(texts)).join('\n');
}

test('secret variables do not leak, and reopening the app keeps the log and runs', async ({
  openApp,
  workspace,
  request,
  bridge,
}) => {
  const secret = 'matkhau-khong-duoc-lo-7719';
  const collection = await workspace.add({
    kind: 'collection',
    ...blankCollection('Đăng nhập'),
    variables: [
      {
        name: 'baseUrl',
        value: 'http://api.invalid',
        description: '',
        secret: false,
        enabled: true,
      },
    ],
  });
  await workspace.call('variables.set', {
    scope: collection,
    name: 'token',
    value: secret,
    secret: true,
  });
  await workspace.add(
    {
      kind: 'request',
      ...blankRequest({ name: 'Vào', url: '{{baseUrl}}/login' }),
      examples: [answer('ok', 200, '{"token":"{{token}}"}', 'Đăng nhập được')],
    },
    { parent: collection },
  );
  let page = await openApp();
  const url = await build(page, 'Đăng nhập');
  const reply = await request.get(`${url}/login`, {
    headers: { Authorization: `Bearer ${secret}` },
  });
  expect(await reply.text()).not.toContain(secret);
  await page.getByRole('tab', { name: /^Log/ }).click();
  await page.getByRole('option', { name: /\/login/ }).click();
  await expect(page.getByText('Request received')).toBeVisible();
  expect(await page.content()).not.toContain(secret);
  // Shown only when pressed, and writes nothing more to disk.
  await button(page, 'Show hidden values').click();
  await expect(page.getByText(`Bearer ${secret}`)).toBeVisible();
  await button(page, 'Hide them').click();
  await expect(page.getByText(`Bearer ${secret}`)).toBeHidden();

  page = await openApp();
  await page
    .getByRole('tab', { name: /Đăng nhập/ })
    .filter(shown)
    .last()
    .click();
  await page.getByRole('tab', { name: 'Runs' }).click();
  await button(page, 'View log').first().click();
  await expect(page.getByRole('option', { name: /\/login/ })).toBeVisible();
  expect(await everything(workspace.path)).not.toContain(secret);
  const data = await everything(join(bridge.folder, 'data'));
  expect(data).toContain('/login');
  expect(await everything(join(bridge.folder, 'data', 'running'))).not.toContain(secret);
});

test('pasting JSON gives a mock, and three sends in history become one mock', async ({
  openApp,
  workspace,
  server,
  request,
}) => {
  const collection = await workspace.add({ kind: 'collection', ...blankCollection('Nguồn') });
  await workspace.add(
    { kind: 'request', ...blankRequest({ name: 'Sách', url: `${server.url}/books` }) },
    { parent: collection },
  );
  const page = await openApp();
  await page.getByRole('button', { name: 'Mocks', exact: true }).first().click();
  await button(page, 'New mock…').click();
  await page.getByRole('radio', { name: 'Paste JSON' }).click();
  await page.getByRole('textbox', { name: 'Path' }).fill('/khach/:id');
  await page.getByRole('textbox', { name: 'JSON to return' }).fill('{"ten":"An 🌷"}');
  await button(page, 'Build and run').click();
  // Before the mock runs, the page shows the port in the file, possibly held by another program.
  const running = page.getByText('Running', { exact: true }).filter(shown).first();
  await expect(running).toBeVisible();
  const url = (await urlOn(page).innerText()).trim();
  expect(await (await request.get(`${url}/khach/7`)).json()).toEqual({ ten: 'An 🌷' });
  // The row button does not carry the browser's default gray background, so the new port text is readable.
  await expect(
    page.getByRole('list', { name: 'Mocks', exact: true }).getByRole('button', { name: /running/ }),
  ).toHaveCSS('background-color', 'rgba(0, 0, 0, 0)');

  await tree(page, 'Nguồn').click();
  await tree(page, /Sách/).click();
  for (let turn = 0; turn < 3; turn += 1) {
    await page.keyboard.press('Meta+Enter');
    await expect.poll(() => server.received.length).toBe(turn + 1);
  }
  await page.getByRole('button', { name: 'History', exact: true }).click();
  const list = page.getByRole('listbox', { name: 'Sends', exact: true });
  await expect(list.getByRole('option')).toHaveCount(3);
  await list.getByRole('option').first().click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Build a mock from all sends of that day' }).click();
  await expect(page.getByRole('list', { name: 'Endpoints the mock answers' })).toContainText(
    '/books',
  );
  await expect(running).toBeVisible();
  const from = (await urlOn(page).innerText()).trim();
  const books = await request.get(`${from}/books`);
  expect((await books.json()).total).toBe(24);
});
