import { execFile, spawn } from 'node:child_process';
import { once } from 'node:events';
import { readFile, symlink, writeFile } from 'node:fs/promises';
import { createServer } from 'node:net';
import { join } from 'node:path';
import { createInterface } from 'node:readline';
import type { APIRequestContext, Page } from '@playwright/test';
import { blankCollection, blankField, blankRequest } from '../../src/state/blank';
import { exampleOf } from '../examples';
import { expect, openSection, type TestWorkspace, test } from './app';
import { commandLine } from './bridge';

const shown = { visible: true } as const;
const button = (page: Page, name: string | RegExp) =>
  page.getByRole('button', { name, exact: typeof name === 'string' }).filter(shown);
const section = (page: Page, name: string | RegExp) =>
  page.getByRole('tab', { name }).filter(shown).first();
const editor = (page: Page, file = 'default.js') =>
  page.getByRole('textbox', { name: `Code of ${file}` });

const order = { khach: 'Lan 🌷', tong: 120 };

/** A collection enough for a mock to add, list, read, change and delete orders. */
async function shop({ add }: TestWorkspace, list = '{"data":[{"id":1,"khach":"An","tong":50}]}') {
  const collection = await add({
    kind: 'collection',
    ...blankCollection('Đơn hàng'),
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
  const json = (text: string) => ({ ...blankRequest({}).body, type: 'json' as const, text });
  const request = async (name: string, method: string, path: string, extra = {}) =>
    add(
      {
        kind: 'request',
        ...blankRequest({ name, method, url: `{{baseUrl}}${path}` }),
        ...extra,
      },
      { parent: collection },
    );
  const listed = await request('Danh sách đơn', 'GET', '/orders', {
    examples: [
      exampleOf('ds', {
        name: '200 OK',
        response: {
          status: 200,
          reason: '',
          headers: [blankField({ name: 'Content-Type', value: 'application/json' })],
          body: list,
          base64: false,
          cut: false,
          language: 'json',
        },
      }),
    ],
  });
  await request('Tạo đơn', 'POST', '/orders', { body: json(JSON.stringify(order)) });
  await request('Xem đơn', 'GET', '/orders/:id');
  await request('Sửa đơn', 'PATCH', '/orders/:id', { body: json(JSON.stringify(order)) });
  await request('Xóa đơn', 'DELETE', '/orders/:id');
  return { collection, listed };
}

const urlOn = async (page: Page) => {
  await expect(page.getByText('Running', { exact: true }).filter(shown).first()).toBeVisible();
  const code = page
    .locator('code')
    .filter({ hasText: /^http:\/\/localhost:\d+$/ })
    .filter(shown)
    .first();
  return (await code.innerText()).trim();
};

async function openMocks(page: Page) {
  await page.getByRole('button', { name: 'Mocks', exact: true }).first().click();
}

/** Builds a code mock from a collection through the "New mock" dialog, returning its URL. */
async function build(page: Page, answers: 'Simple code' | 'Code with data') {
  await openMocks(page);
  await button(page, 'New mock…').click();
  await page.getByRole('radio', { name: answers }).click();
  await button(page, 'Build and run').click();
  return urlOn(page);
}

const text = async (request: APIRequestContext, url: string) => (await request.get(url)).text();

/** Replaces a piece of code and saves, as a user typing. */
async function retype(page: Page, change: (code: string) => string, file = 'default.js') {
  const box = editor(page, file);
  await expect(box).toBeVisible();
  const lines = await box.locator('.cm-line').allTextContents();
  await box.fill(change(lines.join('\n')));
  await page.keyboard.press('Meta+s');
}

test('from a collection, a mock remembering orders, naming missing fields exactly, and resetting', async ({
  openApp,
  workspace,
  request,
}) => {
  await shop(workspace);
  const page = await openApp();
  const url = await build(page, 'Code with data');

  const made = await request.post(`${url}/orders`, { data: order });
  expect(made.status()).toBe(201);
  const { id } = await made.json();
  expect((await (await request.get(`${url}/orders`)).json()).data).toHaveLength(2);
  const edited = await request.patch(`${url}/orders/${id}`, { data: { tong: 99 } });
  expect((await edited.json()).tong).toBe(99);
  expect((await request.delete(`${url}/orders/${id}`)).status()).toBe(204);
  expect((await request.get(`${url}/orders/${id}`)).status()).toBe(404);

  const wrong = await request.post(`${url}/orders`, { data: { khach: 'Bình' } });
  expect(wrong.status()).toBe(400);
  expect(await wrong.text()).toContain('tong');

  await request.post(`${url}/orders`, { data: order });
  await request.post(`${url}/__mock/reset`);
  expect((await (await request.get(`${url}/orders`)).json()).data).toHaveLength(1);

  // The button in the margin of a declaration line opens a draft request calling it.
  await section(page, 'Code').click();
  await page.getByTitle('Try GET /orders/:id').click();
  await expect(page.getByRole('combobox', { name: 'URL' }).filter(shown)).toHaveText(
    `${url}/orders/:id`,
  );
  await page
    .getByRole('tab', { name: /Đơn hàng/ })
    .filter(shown)
    .last()
    .click();

  // The state on screen: editing a key is seen by the next call.
  await section(page, 'State').click();
  const table = page.getByRole('table', { name: 'Mock state' });
  await expect(table).toContainText('orders');
  await button(page, 'Edit orders').click();
  await page.getByRole('textbox', { name: 'JSON value' }).fill('[{"id":7,"khach":"Đào"}]');
  await button(page, 'Save').click();
  await expect.poll(() => text(request, `${url}/orders/7`)).toContain('Đào');
  await button(page, 'Clear state').click();
  await page.getByRole('button', { name: 'Clear state', exact: true }).last().click();
  await expect.poll(async () => (await request.get(`${url}/orders/7`)).status()).toBe(404);

  // Addresses read from the code, clicking goes to the line.
  await section(page, /^Endpoints/).click();
  const addresses = page.getByRole('list', { name: 'Endpoints the mock answers' });
  await expect(addresses.getByRole('listitem')).toHaveCount(5);
  await addresses
    .getByRole('button', { name: /^\/orders\/:id default\.js/ })
    .first()
    .click();
  await expect(editor(page)).toBeFocused();
});

test('editing code changes the next call; broken code keeps the old one running and points at the line', async ({
  openApp,
  workspace,
  request,
}) => {
  const page = await openApp();
  await openMocks(page);
  await button(page, 'New mock…').click();
  await page.getByRole('radio', { name: 'JavaScript' }).click();
  await button(page, 'Build and run').click();
  const url = await urlOn(page);
  await expect.poll(() => text(request, `${url}/hello`)).toContain('Hello');

  await section(page, 'Code').click();
  await retype(page, (code) => code.replace('Hello', 'Chào bạn'));
  await expect.poll(() => text(request, `${url}/hello`)).toContain('Chào bạn');

  await retype(page, (code) => `${code}\nconst x = (;\n`);
  await expect(page.getByText(/^The new code is broken/)).toBeVisible();
  expect(await text(request, `${url}/hello`)).toContain('Chào bạn');
  await section(page, /^Endpoints/).click();
  await button(page, /^Go to line \d+/).click();
  await expect(editor(page)).toBeFocused();

  // Editing with an external editor.
  const file = join(workspace.path, 'mocks/mock-javascript/default.js');
  const good = (await readFile(file, 'utf8')).replace('const x = (;', '');
  await writeFile(file, good.replace('Chào bạn', 'Tạm biệt'));
  await expect.poll(() => text(request, `${url}/hello`)).toContain('Tạm biệt');
  await expect(page.getByText(/^The new code is broken/)).toBeHidden();
  await expect(editor(page)).toContainText('Tạm biệt');

  // An endless loop is cut and the state stays.
  await writeFile(
    file,
    [
      "const http = require('http');",
      'http.createServer(async (req, res) => {',
      "  if (req.url === '/treo') for (;;);",
      "  res.end(String(await pm.state.increment('n')));",
      '}).listen(process.env.PORT);',
    ].join('\n'),
  );
  await expect.poll(() => text(request, `${url}/dem`)).toBe('1');
  expect((await request.get(`${url}/treo`, { timeout: 30_000 })).status()).toBe(503);
  await expect.poll(() => text(request, `${url}/dem`)).toBe('2');
});

test('code cannot read files, send requests or leave the mock folder', async ({
  openApp,
  workspace,
  request,
  bridge,
}) => {
  const page = await openApp();
  await openMocks(page);
  await button(page, 'New mock…').click();
  await page.getByRole('radio', { name: 'JavaScript' }).click();
  await button(page, 'Build and run').click();
  const url = await urlOn(page);
  const outside = join(bridge.folder, 'ngoai.js');
  await writeFile(outside, "module.exports = 'chuyen-rieng-tu';\n");
  await symlink(outside, join(workspace.path, 'mocks/mock-javascript/loi-tat.js'));
  await writeFile(
    join(workspace.path, 'mocks/mock-javascript/default.js'),
    [
      'module.exports = async (req) => {',
      '  const tries = {',
      "    fs: () => require('fs'),",
      "    send: () => pm.sendRequest('http://example.com'),",
      "    up: () => require('../../../ngoai'),",
      "    link: () => require('./loi-tat'),",
      '  };',
      '  try {',
      '    return { body: String(await tries[req.url.slice(1)]?.()) };',
      '  } catch (error) {',
      '    return { status: 500, body: error.message };',
      '  }',
      '};',
    ].join('\n'),
  );
  await expect.poll(() => text(request, `${url}/fs`)).toContain('sandbox');
  expect(await text(request, `${url}/send`)).toContain('mock');
  for (const path of ['up', 'link']) {
    const answer = await request.get(`${url}/${path}`);
    expect(answer.status()).toBe(500);
    expect(await answer.text()).not.toContain('chuyen-rieng-tu');
  }
});

test('when the collection changes unedited code updates itself, edited code asks and can be kept', async ({
  openApp,
  workspace,
  request,
}) => {
  const { listed } = await shop(workspace);
  const page = await openApp();
  const url = await build(page, 'Simple code');
  await expect.poll(() => text(request, `${url}/orders`)).toContain('An');

  const change = async (name: string) => {
    const view = await workspace.call('item.read', { id: listed });
    const doc = view.doc as typeof view.doc & { examples: { response: { body: string } }[] };
    const examples = doc.examples.map((one) => ({
      ...one,
      response: { ...one.response, body: `{"data":[{"id":1,"khach":"${name}"}]}` },
    }));
    await workspace.call('item.save', {
      id: listed,
      doc: { ...doc, examples } as typeof view.doc,
      revision: view.revision,
    });
  };
  await change('Bình');
  await expect.poll(() => text(request, `${url}/orders`)).toContain('Bình');

  await section(page, 'Code').click();
  await retype(page, (code) => code.replace('Bình', 'Mine'));
  await expect.poll(() => text(request, `${url}/orders`)).toContain('Mine');
  await change('Cường');
  const warned = page.getByText(/^The collection changed, but you edited the code/);
  await expect(warned).toBeVisible();
  await button(page, 'Review differences').click();
  const dialog = page.getByRole('dialog', { name: 'The source changed' });
  await expect(dialog).toContainText('Cường');
  await expect(dialog).toContainText('Mine');
  await expect(dialog.locator('.cm-scroller')).toHaveCSS('font-family', /mono/i);
  await page.keyboard.press('Escape');
  const file = join(workspace.path, 'mocks/don-hang/default.js');
  const mine = await readFile(file, 'utf8');
  await button(page, 'Keep my code').click();
  await expect(warned).toBeHidden();
  expect(await readFile(file, 'utf8')).toBe(mine);

  // Next time the source changes again, parts can be taken one by one.
  await change('Dũng');
  await expect(warned).toBeVisible();
  await button(page, 'Review differences').click();
  await dialog.getByRole('button', { name: 'Use new' }).first().click();
  await button(page, 'Save code').click();
  await expect.poll(() => text(request, `${url}/orders`)).toContain('Dũng');
  await expect(warned).toBeHidden();
});

test('one state per session, still there after reopening the app', async ({
  openApp,
  workspace,
  request,
}) => {
  await shop(workspace);
  let page = await openApp();
  const url = await build(page, 'Code with data');
  await section(page, 'Settings').click();
  await page.getByRole('switch', { name: /Keep separate state per session/ }).click();
  await page.keyboard.press('Meta+s');
  const post = (session: string, khach: string) =>
    request.post(`${url}/orders`, {
      data: { khach, tong: 1 },
      headers: { 'x-mock-session': session },
    });
  const names = async (session: string) => {
    const answer = await request.get(`${url}/orders`, {
      headers: { 'x-mock-session': session },
    });
    return (await answer.json()).data.map((one: { khach: string }) => one.khach);
  };
  // Waits for the mock to read the new settings: with sessions separated, a call without one gets a cookie.
  await expect
    .poll(async () => (await request.get(`${url}/orders`)).headers()['set-cookie'] ?? '')
    .toContain('pm_mock_session');
  await post('mot', 'Một');
  await post('hai', 'Hai');
  expect(await names('mot')).toContain('Một');
  expect(await names('mot')).not.toContain('Hai');

  await section(page, 'State').click();
  await page.getByRole('combobox', { name: 'Session' }).click();
  await page.getByRole('option', { name: 'Session hai' }).click();
  const table = page.getByRole('table', { name: 'Mock state' });
  await expect(table).toBeVisible();
  expect((await request.get(`${url}/orders/khong-co`)).status()).toBe(404);
  await button(page, 'Stop').click();
  // The final state of a past run can be viewed and not edited.
  await section(page, 'Runs').click();
  await expect(page.getByRole('list', { name: 'Runs' })).toContainText('1 answered 404');
  await button(page, 'View state').click();
  await expect(table).toContainText('orders');
  await expect(button(page, 'Edit orders')).toHaveCount(0);

  page = await openApp();
  await page
    .getByRole('tab', { name: /Đơn hàng/ })
    .filter(shown)
    .last()
    .click();
  await section(page, 'State').click();
  await expect(page.getByRole('table', { name: 'Mock state' })).toContainText('orders');
  await button(page, 'Clear state').click();
  await page.getByRole('button', { name: 'Clear state', exact: true }).last().click();
  await expect(page.getByText('No state yet')).toBeVisible();
});

test('build a mock from a dataset, and the code can query it', async ({
  openApp,
  workspace,
  request,
}) => {
  await writeFile(join(workspace.path, 'khach.csv'), 'id,ten\n1,An 🌷\n2,Bình\n');
  await workspace.add({
    kind: 'dataset',
    name: 'Cửa hàng',
    description: '',
    sources: [{ id: 's1', name: 'khach', kind: 'file', path: 'khach.csv' }],
    views: [],
  });
  const page = await openApp();
  await page.getByRole('button', { name: 'Data', exact: true }).first().click();
  await button(page, 'Cửa hàng').click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Build mock' }).click();
  // The data is copied into code kept in Git, so the app asks first.
  await page.getByRole('dialog').getByRole('button', { name: 'Build mock' }).click();
  const url = await urlOn(page);
  await expect.poll(() => text(request, `${url}/khach/2`)).toContain('Bình');
  const added = await request.post(`${url}/khach`, { data: { ten: 'Chi' } });
  expect((await added.json()).id).toBe(3);

  // The source name shown in the mock settings, not the ID.
  await section(page, 'Settings').click();
  await expect(page.getByText(/Generated from Cửa hàng\./)).toBeVisible();

  await section(page, 'Code').click();
  await retype(
    page,
    () =>
      "module.exports = async (req) => {\n  const found = await pm.datasets('Cửa hàng').executeQuery('SELECT ten FROM khach WHERE id = ?', [Number(req.query.id)]);\n  return { body: (await found.toArray())[0].ten };\n};",
  );
  await expect.poll(() => text(request, `${url}/?id=1`)).toContain('An 🌷');

  // The "New mock" dialog can also pick a dataset.
  await openMocks(page);
  await button(page, 'New mock').click();
  await page.getByRole('radio', { name: 'Data', exact: true }).click();
  await page.getByRole('radio', { name: 'Dataset' }).click();
  await button(page, 'Build and run').click();
  await expect(button(page, /^Cửa hàng 2, .*running/)).toBeVisible();
});

test('the command line generates, runs, lists, reads logs and stops mocks', async ({
  workspace,
  bridge,
  request,
}) => {
  await shop(workspace);
  const env = {
    ...process.env,
    HOME: join(bridge.folder, 'nha'),
    S1POST_DATA: join(bridge.folder, 'data'),
  };
  const s1post = (...args: string[]) =>
    new Promise<{ code: number; out: string; err: string }>((done) => {
      execFile(commandLine, ['mock', ...args], { cwd: workspace.path, env }, (error, out, err) =>
        done({ code: typeof error?.code === 'number' ? error.code : 0, out, err }),
      );
    });
  expect((await s1post('generate', 'Đơn hàng', '--mode', 'stateful')).code).toBe(0);
  const again = await s1post('generate', 'Đơn hàng', '--json');
  expect(again.code).toBe(1);
  expect(JSON.parse(again.err).error).toContain('--force');
  const idle = await s1post('stop', 'Đơn hàng', '--json');
  expect(JSON.parse(idle.out)).toMatchObject({ wasRunning: false });

  const taken = createServer().listen(0);
  await once(taken, 'listening');
  const busy = (taken.address() as { port: number }).port;
  const refused = await s1post('run', 'Đơn hàng', '-p', String(busy));
  expect(refused.code).toBe(2);
  taken.close();

  const child = spawn(
    commandLine,
    ['mock', 'run', 'Đơn hàng', '-p', 'auto', '--output', 'ndjson'],
    {
      cwd: workspace.path,
      env,
    },
  );
  const lines = createInterface({ input: child.stdout })[Symbol.asyncIterator]();
  const listening = JSON.parse((await lines.next()).value ?? '{}');
  const exited = once(child, 'exit');
  const url = `http://localhost:${listening.port}`;
  expect((await request.get(`${url}/orders/999`)).status()).toBe(404);
  const listed = JSON.parse((await s1post('list', '--json')).out);
  expect(listed[0].running.port).toBe(listening.port);
  await expect
    .poll(async () => (await s1post('log', '--status', '404', '--json')).out)
    .toContain('/orders/999');
  const stopped = await s1post('stop', 'Đơn hàng', '--json');
  expect(JSON.parse(stopped.out)).toMatchObject({ wasRunning: true, forced: false });
  await exited;

  const gone = await s1post('delete', 'Đơn hàng', '--json');
  expect(JSON.parse(gone.out)).toMatchObject({ trashed: true });
  const trash = await workspace.call('trash.list', {});
  expect(trash.map((one) => one.kind)).toContain('mock');
  await workspace.call('trash.restore', { id: trash[0]?.id ?? '' });
  expect(JSON.parse((await s1post('list', '--json')).out)).toHaveLength(1);
});

test('insert a match against a saved request, and the code returns its example', async ({
  openApp,
  workspace,
  request,
}) => {
  await shop(workspace);
  const page = await openApp();
  const url = await build(page, 'Simple code');
  await section(page, 'Code').click();
  await editor(page).fill('module.exports = (req, res) => {\n\n};');
  // Puts the cursor on a blank line inside the function.
  await page.keyboard.press('ArrowUp');
  await button(page, 'Insert').click();
  await page.getByRole('menuitem', { name: 'Match a saved request…' }).click();
  const picker = page.getByRole('dialog', { name: 'Choose a saved request' });
  await picker.getByText('Danh sách đơn').click();
  await picker.getByRole('button', { name: 'Insert' }).click();
  await expect(editor(page)).toContainText("pm.mock.matchRequest('Danh sách đơn #");
  await page.keyboard.press('Meta+s');
  await expect.poll(() => text(request, `${url}/orders`)).toContain('An');
});

test('a state of thousands of keys still opens fast, searches and edits by keyboard', async ({
  openApp,
  workspace,
  request,
}) => {
  const id = await workspace.add({
    kind: 'mock',
    name: 'Nhiều khóa',
    description: '',
    collection: null,
    environment: null,
    port: 4500,
    cors: true,
    match: { body: false, headers: [], loose: false },
    address: null,
    answers: 'code',
    scenarios: [
      {
        name: 'default',
        default: true,
        pins: {},
        faults: { only: [] },
        code: [
          'module.exports = async (req) => {',
          "  if (req.url === '/doc') return { body: await pm.state.get('khóa 10') };",
          "  for (let i = 0; i < 3000; i++) await pm.state.set('khóa ' + i, { so: i });",
          "  return { body: 'xong' };",
          '};',
        ].join('\n'),
      },
    ],
    helpers: [],
  } as never);
  const started = await workspace.call('mock.start', { mock: id });
  const url = (started as { url: string }).url;
  expect(await text(request, `${url}/`)).toBe('xong');
  const page = await openApp();
  await openMocks(page);
  await button(page, /^Nhiều khóa/).click();
  await section(page, 'State').click();
  const table = page.getByRole('table', { name: 'Mock state' });
  const rows = table.getByRole('row');
  await expect(rows.nth(1)).toContainText('khóa 1');
  expect(await rows.count()).toBeLessThan(120);
  await expect(rows.nth(2)).toContainText('khóa 2');

  const find = page.getByRole('searchbox', { name: 'Find by key' });
  await find.fill('KHOA 10');
  await expect(rows.first()).toContainText('khóa 10');
  await find.press('Tab');
  await page.keyboard.press('Tab');
  await button(page, 'Edit khóa 10').focus();
  await page.keyboard.press('Enter');
  const box = page.getByRole('textbox', { name: 'JSON value' });
  await expect(box).toBeFocused();
  await box.fill('"sửa rồi"');
  await page.keyboard.press('Tab');
  await button(page, 'Save').press('Enter');
  await expect.poll(() => text(request, `${url}/doc`)).toBe('sửa rồi');
  await expect(rows.first()).toContainText('sửa rồi');
  await find.fill('không có khóa này');
  await expect(page.getByText('No matching keys')).toBeVisible();
});

test('a scenario with a very long name does not push its settings off a narrow window', async ({
  openApp,
  workspace: _,
  page,
}) => {
  await page.setViewportSize({ width: 880, height: 700 });
  await openApp();
  await openSection(page, 'Mocks');
  await button(page, 'New mock…').first().click();
  await page.getByRole('radio', { name: 'JavaScript', exact: true }).click();
  await page
    .getByRole('dialog')
    .getByRole('button', { name: /^Create|^Build/ })
    .last()
    .click();
  await section(page, /^Scenario/).click();
  await button(page, 'Rename scenario').click();

  await page.getByRole('textbox', { name: 'Scenario name' }).fill('x'.repeat(100));
  await page.keyboard.press('Enter');
  const heading = page.getByRole('heading', { name: /^x+$/ });
  await expect(heading).toBeVisible();
  const past = await heading.evaluate((title) => {
    const box = title.parentElement?.parentElement;
    return box ? box.scrollWidth - box.clientWidth : -1;
  });
  expect(past).toBe(0);
});
