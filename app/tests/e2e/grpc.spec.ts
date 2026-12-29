import { copyFile, mkdir, readdir, readFile, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import type { Locator, Page } from '@playwright/test';
import { blankGrpc } from '../../src/features/grpc/blank';
import { blankCollection, blankEnvironment, blankField, blankRequest } from '../../src/state/blank';
import { expect, test } from './app';
import { chooseMethod, code, methodBox, openSaved, pickPath, tab } from './grpcPage';
import { startGrpc } from './grpcServer';

const PROTO = join(import.meta.dirname, '../../../crates/testkit/grpc');

const address = (page: Page) =>
  page.getByRole('combobox', { name: 'URL' }).filter({ visible: true });
const editor = (page: Page) =>
  page.getByRole('textbox', { name: 'Message', exact: true }).filter({ visible: true });
const invoke = (page: Page) =>
  page.getByRole('button', { name: 'Invoke', exact: true }).filter({ visible: true }).click();
const shows = (page: Page, text: string | RegExp) =>
  expect(page.getByText(text).filter({ visible: true }).first()).toBeVisible();
const messages = (page: Page) => page.getByRole('listbox', { name: 'Messages' });
const count = (page: Page, text: string | RegExp) =>
  expect(page.getByText(/^[\d,]+ (messages?|matching)$/)).toHaveText(text);

async function newGrpc(page: Page): Promise<void> {
  await page.keyboard.press('Meta+k');
  await page.keyboard.type('New gRPC request');
  await page.keyboard.press('Enter');
  await expect(address(page)).toBeFocused();
}

test('paste an address, choose a method, compose with suggestions, call, save and reopen with the server off', async ({
  openApp,
  workspace,
}) => {
  const server = await startGrpc();
  const parent = await workspace.add({ kind: 'collection', ...blankCollection('Cửa hàng') });
  await workspace.add(
    { kind: 'request', ...blankRequest({ name: 'Lấy sách', url: 'http://a.test' }) },
    { parent },
  );
  const page = await openApp();
  await newGrpc(page);
  await page.keyboard.insertText(server.host);
  await page.keyboard.press('Tab');
  await chooseMethod(page, 'Echo');
  await expect(editor(page)).toContainText('customer_name');

  await editor(page).click();
  await page.keyboard.press('Meta+a');
  await page.keyboard.type('{"cus');
  await page.getByRole('option', { name: /customer_name/ }).click();
  await page.keyboard.type('Lan');
  await expect(editor(page)).toHaveText('{"customer_name": "Lan"}');

  await invoke(page);
  await code(page, '0 OK');
  await shows(page, /"customer_name"/);
  expect(server.of('Echo')).toHaveLength(1);
  expect(server.of('Echo')[0]?.messages[0]?.includes('Lan')).toBe(true);

  await page.keyboard.press('Meta+s');
  const dialog = page.getByRole('dialog', { name: 'Save item' });
  await dialog.getByRole('textbox', { name: 'Name' }).fill('Đặt đơn');
  await dialog.getByText('Cửa hàng').click();
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(dialog).toHaveCount(0);
  server.stop();

  await openApp();
  await page.getByRole('treeitem', { name: /Cửa hàng/ }).click();
  await page.getByRole('treeitem', { name: /Đặt đơn/ }).click();
  await expect(address(page)).toHaveValue(server.host);
  await expect(editor(page)).toHaveText('{"customer_name": "Lan"}');
  await methodBox(page).click();
  await expect(page.getByRole('option')).toHaveCount(7);
});

test('a server without reflection: choose the .proto file, point only at the missing folder and call', async ({
  openApp,
  workspace,
  bridge,
}) => {
  const server = await startGrpc({ reflection: false });
  const source = join(bridge.folder, 'protos');
  for (const file of ['api/shop.proto', 'api/shared/money.proto', 'vendor/common/page.proto']) {
    await mkdir(join(source, file, '..'), { recursive: true });
    await copyFile(join(PROTO, file), join(source, file));
  }
  const page = await openSaved({ workspace, openApp }, { name: 'Đơn hàng', url: server.host });
  await methodBox(page).click();
  await shows(
    page,
    'The server does not have reflection turned on. Choose a .proto file to get the method list',
  );
  await page.getByRole('button', { name: 'Choose a .proto file' }).click();

  await page.getByRole('button', { name: 'Add file…' }).click();
  await pickPath(page, join(source, 'api/shop.proto'));
  await page.getByRole('button', { name: 'Copy into workspace' }).click();
  // The next step must be visible at once, not below the pane edge.
  const choose = page.getByRole('button', {
    name: 'Choose the folder that contains common/page.proto',
  });
  await expect(choose).toBeInViewport({ ratio: 1 });
  // An import file right beside the chosen one was copied along, leaving only files in other folders.
  await expect(page.getByRole('list', { name: 'Problems in the definition' })).not.toContainText(
    'shared/money.proto',
  );
  await choose.click();
  await pickPath(page, join(source, 'vendor'));
  await expect(page.getByRole('list', { name: 'Problems in the definition' })).toHaveCount(0);

  await chooseMethod(page, 'Echo');
  await tab(page, /^Message/).click();
  await editor(page).fill('{"customer_name": "Mai"}');
  await page.keyboard.press('Meta+Enter');
  await code(page, '0 OK');

  // Editing the file in another app then returning lists methods from the new file.
  const copy = await findFile(workspace.path, 'shop.proto');
  const text = await readFile(copy, 'utf8');
  await writeFile(copy, text.replace('rpc Echo(Order)', 'rpc Repeat(Order)'));
  await page.evaluate(() => window.dispatchEvent(new Event('focus')));
  await methodBox(page).click();
  await expect(page.getByRole('option', { name: /^Repeat/ })).toBeVisible();
});

async function findFile(folder: string, name: string): Promise<string> {
  const entries = await readdir(folder, { recursive: true, withFileTypes: true });
  const found = entries.find((entry) => entry.isFile() && entry.name === name);
  if (!found) throw new Error(`no ${name}`);
  return join(found.parentPath, found.name);
}

async function send(page: Page, text: string): Promise<void> {
  await editor(page).fill(text);
  await page.getByRole('button', { name: 'Send message' }).filter({ visible: true }).click();
}

test('bidirectional stream: send three messages, filter, search, delete and restore, end and view trailers', async ({
  openApp,
  workspace,
}) => {
  const server = await startGrpc();
  const chat = { name: 'Trò chuyện', url: server.host, method: 'shop.v1.Orders/Chat' };
  const page = await openSaved({ workspace, openApp }, chat);
  await invoke(page);
  await expect(methodBox(page)).toContainText('bidirectional');
  for (const name of ['Một', 'Hai', 'Ba']) await send(page, `{"customer_name": "${name}"}`);
  // Pressing send does not take focus from the editor.
  await expect(editor(page)).toBeFocused();
  await expect.poll(() => server.of('Chat')[0]?.messages.length).toBe(3);
  await expect(messages(page).getByRole('option', { name: /Received/ })).toHaveCount(3);

  await page.getByRole('combobox', { name: 'Direction' }).click();
  await page.getByRole('option', { name: 'Received', exact: true }).click();
  await count(page, '3 matching');
  await page.getByRole('searchbox', { name: 'Search messages' }).fill('Hai');
  await count(page, '1 matching');
  await page.getByRole('searchbox', { name: 'Search messages' }).fill('');
  await page.getByRole('combobox', { name: 'Direction' }).click();
  await page.getByRole('option', { name: 'Both directions' }).click();

  await page.getByRole('button', { name: 'Clear all messages' }).click();
  await count(page, '0 messages');
  await page.getByRole('button', { name: 'Undo' }).click();
  await expect(messages(page).getByRole('option', { name: /Received/ })).toHaveCount(3);

  await page.getByRole('button', { name: 'Finish sending' }).click();
  await code(page, '0 OK');
  await shows(page, 'Server closed: 0 OK');
  // A line saying what the connection did is not a message, so it has no size.
  await expect(messages(page).getByRole('option', { name: /Server closed/ })).not.toContainText(
    /\d B$/,
  );
  await tab(page, /^Trailers/).click();
  await shows(page, 'x-cost');

  await invoke(page);
  await send(page, '{"customer_name": "Bốn"}');
  await page
    .getByRole('button', { name: /^Cancel/ })
    .filter({ visible: true })
    .click();
  await expect.poll(() => server.of('Chat')[1]?.cancelled).toBe(true);
  server.stop();
});

test('composed messages: rename, reorder, delete by key, then send several to the server', async ({
  openApp,
  workspace,
}) => {
  const server = await startGrpc();
  const collect = {
    name: 'Gom đơn',
    url: server.host,
    method: 'shop.v1.Orders/Collect',
    messages: [
      { name: '', text: '{"customer_name": "Một"}' },
      { name: 'Hai', text: '{"customer_name": "Hai"}' },
    ],
  };
  const page = await openSaved({ workspace, openApp }, collect);
  // Opening a saved request does not ask the server; ask here to learn the method takes many messages.
  await page.getByRole('button', { name: 'Load the definition' }).click();
  await expect(methodBox(page)).toContainText('client streaming');
  const list = page.getByRole('list', { name: 'Composed messages' });
  const named = (name: string) => list.getByRole('button', { name, exact: true });

  // Click then use keys at once, without tabbing back.
  await named('Hai').click();
  await page.keyboard.press('F2');
  await page.getByRole('textbox', { name: 'New name' }).fill('Đơn gấp 🚚');
  await page.keyboard.press('Enter');
  // Focus stays on the message and follows it when reordered.
  const first = list.getByRole('listitem').first();
  await page.keyboard.press('Alt+ArrowUp');
  await expect(first).toContainText('Đơn gấp');
  await page.keyboard.press('Alt+ArrowDown');
  await expect(first).toContainText('Message 1');
  await page.keyboard.press('Alt+ArrowUp');
  await expect(named('Đơn gấp 🚚')).toBeFocused();
  await page.keyboard.press('Delete');
  await expect(list.getByRole('listitem')).toHaveCount(1);
  await page.getByRole('button', { name: 'Undo' }).click();
  await expect(list.getByRole('listitem')).toHaveCount(2);

  await page.keyboard.press('Meta+Enter');
  await page.getByRole('button', { name: 'Send all messages' }).click();
  await expect.poll(() => server.of('Collect')[0]?.messages.length).toBe(2);
  await page.getByRole('button', { name: 'Finish sending' }).click();
  await code(page, '0 OK');
  await expect(page.getByRole('tab', { name: 'Response' })).toHaveAttribute(
    'aria-selected',
    'true',
  );
  server.stop();
});

test('past the deadline sent messages are kept; with wrong TLS a button retries the right way', async ({
  openApp,
  workspace,
  bridge,
}) => {
  const plain = await startGrpc();
  const secure = await startGrpc({ tlsIn: bridge.folder });
  const page = await openSaved(
    { workspace, openApp },
    {
      name: 'Chờ',
      url: plain.host,
      method: 'shop.v1.Orders/Wait',
      options: { deadlineMs: 300, serverName: '', showDefaults: false, maxMessageMb: null },
      messages: [{ name: '', text: '{"customer_name": "giữ lại"}' }],
    },
  );
  await invoke(page);
  await code(page, '4 DEADLINE_EXCEEDED');
  await expect(messages(page).getByRole('option', { name: /giữ lại/ })).toBeVisible();

  await chooseMethod(page, 'Echo');
  await address(page).fill(`grpcs://${secure.host}`);
  await invoke(page);
  await shows(page, /certificate/i);
  await expect(page.getByRole('button', { name: 'Open Certificates' })).toBeVisible();
  await page
    .getByRole('button', {
      name: 'Turn off certificate verification for this request and call again',
    })
    .click();
  await code(page, '0 OK');
  await tab(page, /^Settings/).click();
  await expect(
    page.getByRole('combobox', { name: "Verify the server's certificate" }),
  ).toContainText('Off');

  await address(page).fill(`grpc://${secure.host}`);
  await invoke(page);
  await page.getByRole('button', { name: 'Retry with TLS' }).click();
  await code(page, '0 OK');
  await expect(address(page)).toHaveValue(`grpcs://${secure.host}`);

  await address(page).fill(`grpcs://${plain.host}`);
  await invoke(page);
  await page.getByRole('button', { name: 'Retry without TLS' }).click();
  await code(page, '0 OK');
  plain.stop();
  secure.stop();
});

test('before calling: one dialog both asks a question in the message and confirms the production environment', async ({
  openApp,
  workspace,
}) => {
  const server = await startGrpc();
  await workspace.add({
    kind: 'environment',
    ...blankEnvironment('Đang chạy thật'),
    careful: true,
    confirmChanges: true,
  });
  const page = await openSaved(
    { workspace, openApp },
    {
      name: 'Đặt thật',
      url: server.host,
      method: 'shop.v1.Orders/Echo',
      messages: [{ name: '', text: '{"customer_name": "{{?Tên khách}}"}' }],
    },
  );
  await page.getByRole('button', { name: /^Environment:/ }).click();
  await page
    .getByRole('dialog', { name: 'Choose environment' })
    .getByRole('button', { name: /Đang chạy thật/ })
    .first()
    .click();

  await invoke(page);
  const confirm = page.getByRole('dialog', { name: 'Call Echo in Đang chạy thật?' });
  await confirm.getByRole('button', { name: 'Cancel', exact: true }).click();
  await expect(confirm).toHaveCount(0);
  expect(server.of('Echo')).toHaveLength(0);

  await invoke(page);
  await confirm.getByRole('textbox', { name: 'Tên khách' }).fill('Lan');
  await confirm.getByRole('button', { name: 'Call anyway' }).click();
  await code(page, '0 OK');
  expect(server.of('Echo')).toHaveLength(1);
  expect(server.of('Echo')[0]?.messages[0]?.includes('Lan')).toBe(true);

  // gRPC requests do not run scripts or offer values to other requests yet, so do not offer those.
  const answered = page.getByRole('textbox', { name: 'Response body' });
  await answered.getByText('"customer_name"').click({ button: 'right' });
  await expect(page.getByRole('menuitem', { name: 'Copy value' })).toBeVisible();
  await expect(page.getByRole('menuitem', { name: 'Save to variable…' })).toBeVisible();
  await expect(page.getByRole('menuitem', { name: /Test|Copy a variable/ })).toHaveCount(0);
  server.stop();
});

test('a collection of only gRPC requests does not say it is empty on the run page', async ({
  openApp,
  workspace,
}) => {
  const parent = await workspace.add({ kind: 'collection', ...blankCollection('Chỉ gRPC') });
  await workspace.add(blankGrpc({ name: 'Đặt đơn', url: 'localhost:1' }), { parent });
  const page = await openApp();
  await page.getByRole('treeitem', { name: /Chỉ gRPC/ }).click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Run…' }).click();
  await shows(page, "Skipping 1 gRPC request item: collection runs can't run them yet.");
  await shows(page, 'Nothing here can be run yet');
  await expect(page.getByText('No requests')).toHaveCount(0);
});

const VALUE = 'khoa-ket-grpc/rat+bi mat=2026';
const FORMS = [VALUE, encodeURIComponent(VALUE), Buffer.from(VALUE).toString('base64')];

async function leaksIn(folder: string): Promise<string[]> {
  const entries = await readdir(folder, { recursive: true, withFileTypes: true });
  const leaks: string[] = [];
  for (const { parentPath, name } of entries.filter((entry) => entry.isFile())) {
    const content = await readFile(join(parentPath, name));
    if (FORMS.some((form) => content.includes(form))) leaks.push(join(parentPath, name));
  }
  return leaks;
}

test('vault items reach the server and stay out of files, console and screen', async ({
  openApp,
  workspace,
  bridge,
}) => {
  const server = await startGrpc();
  await bridge.call('vault.add', { name: 'Khóa gRPC', value: VALUE, domains: [] });
  await bridge.call('vault.add', { name: 'Khóa riêng', value: 'chi-mot-may', domains: ['a.test'] });
  const secret = '{{vault:Khóa gRPC}}';
  const page = await openSaved(
    { workspace, openApp },
    {
      name: 'Bí mật',
      url: server.host,
      method: 'shop.v1.Orders/Echo',
      metadata: [blankField({ name: 'x-khoa', value: secret })],
      messages: [{ name: '', text: `{"customer_name": "${secret}"}` }],
    },
  );
  await invoke(page);
  await code(page, '0 OK');
  const [call] = server.of('Echo');
  expect(Buffer.from(String(call?.headers['x-khoa']), 'latin1').toString()).toBe(VALUE);
  expect(call?.messages[0]?.includes(VALUE)).toBe(true);

  await page
    .getByRole('contentinfo')
    .getByRole('button', { name: /Console/ })
    .click();
  const log = page.getByRole('log', { name: 'Console' });
  await log.getByRole('button', { name: /requestMetadata/ }).click();
  await log.getByRole('button', { name: /x-khoa/ }).click();
  await expect(log).toContainText('x-khoa');
  await expect(log).not.toContainText(VALUE);
  await page.keyboard.press('Meta+s');
  expect(await leaksIn(bridge.folder)).toEqual([]);

  await tab(page, /^Metadata/)
    .first()
    .click();
  const value = page.getByRole('combobox', { name: 'Value, row 1' }).filter({ visible: true });
  await value.fill('{{vault:Khóa riêng}}');
  await invoke(page);
  await shows(page, /may not be sent to/);
  expect(server.of('Echo')).toHaveLength(1);
  server.stop();
});

test('twenty thousand messages still scroll, search and type smoothly', async ({
  openApp,
  workspace,
}) => {
  test.setTimeout(90_000);
  const server = await startGrpc();
  const page = await openSaved(
    { workspace, openApp },
    {
      name: 'Nhiều tin',
      url: server.host,
      method: 'shop.v1.Orders/Spread',
      messages: [{ name: '', text: '{"customer_name": "đơn", "cash": 20000}' }],
    },
  );
  const started = Date.now();
  await invoke(page);
  await count(page, /^20,00\d messages$/);
  await code(page, '0 OK');
  const received = Date.now() - started;
  expect(await messages(page).getByRole('option').count()).toBeLessThan(100);

  const scrolled = await frames(page, messages(page), async () => {
    for (let step = 0; step < 30; step++) await page.mouse.wheel(0, 2000);
  });
  const typed = await frames(page, editor(page), async () => {
    await page.keyboard.press('End');
    await page.keyboard.type('          ', { delay: 30 });
  });
  const searching = Date.now();
  await page.getByRole('searchbox', { name: 'Search messages' }).fill('"id": "19999"');
  await count(page, '1 matching');
  const found = Date.now() - searching;
  test.info().annotations.push({
    type: 'measurement',
    description: `receive ${received} ms, longest frame scrolling ${scrolled} ms, typing ${typed} ms, search ${found} ms`,
  });
  expect(scrolled).toBeLessThan(250);
  expect(typed).toBeLessThan(250);
  expect(found).toBeLessThan(3000);
  server.stop();
});

/** The longest gap between two frames while `act` runs. */
async function frames(page: Page, over: Locator, act: () => Promise<void>): Promise<number> {
  await over.click();
  await page.evaluate(() => {
    const watch = { last: performance.now(), longest: 0, on: true };
    Object.assign(window, { watch });
    const tick = (at: number) => {
      watch.longest = Math.max(watch.longest, at - watch.last);
      watch.last = at;
      if (watch.on) requestAnimationFrame(tick);
    };
    requestAnimationFrame(tick);
  });
  await act();
  return page.evaluate(() => {
    const { watch } = window as unknown as { watch: { longest: number; on: boolean } };
    watch.on = false;
    return Math.round(watch.longest);
  });
}
