import { readFile } from 'node:fs/promises';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import type { Page } from '@playwright/test';
import { blankCollection, blankRequest } from '../../src/state/blank';
import { expect, type TestWorkspace, test } from './app';

const BOOKS = JSON.stringify({
  items: [
    { name: 'Số đỏ', price: 90000 },
    { name: 'Tắt đèn', price: 70000 },
  ],
});

const tab = (page: Page, list: string, name: RegExp) =>
  page.getByRole('tablist', { name: list }).getByRole('tab', { name });
const inside = (page: Page) =>
  page.locator('iframe[title="Visualizer page"]').filter({ visible: true }).contentFrame();

/** A request with a post-response script, open and sent once. */
async function open(
  openApp: () => Promise<Page>,
  workspace: TestWorkspace,
  url: string,
  script: string,
): Promise<Page> {
  const collection = await workspace.add({ kind: 'collection', ...blankCollection('Kho') });
  const doc = blankRequest({ name: 'Sách', url });
  await workspace.add(
    { kind: 'request', ...doc, scripts: { beforeRequest: '', afterResponse: script } },
    { parent: collection },
  );
  const page = await openApp();
  await page.getByRole('treeitem', { name: /Kho/ }).click();
  await page.keyboard.press('ArrowRight');
  await page.getByRole('treeitem', { name: /Sách/ }).dblclick();
  await page.getByRole('button', { name: 'Send', exact: true }).click();
  return page;
}

const visualize = async (page: Page) => {
  const button = page.getByRole('button', { name: 'Visualize', exact: true });
  if ((await button.getAttribute('aria-pressed')) !== 'true') await button.click();
};

const table = `
<link rel="stylesheet" href="https://cdn.example.test/kieu.css">
<script src="https://cdn.example.test/thu-vien.js"></script>
<h1>Sách</h1>
<p id="lib"></p>
<script>document.getElementById('lib').textContent = window.library;</script>
<table>{{#each items}}<tr><td>{{name}}</td><td>{{currency price}}</td></tr>{{/each}}</table>
<p id="count"></p>
<a href="https://example.com/sach">Xem thêm</a>
<svg width="80" height="20"><a href="https://example.com/cot"><text y="15">Cột một</text></a></svg>
<script>
pm.getData((error, data) => {
  document.getElementById('count').textContent = data.items.length + ' cuốn';
});
</script>`;

test('build a table with pm.visualizer, open a link outside, open its own tab and save to file', async ({
  openApp,
  server,
  workspace,
  bridge,
  page,
}) => {
  server.files.set('/books', BOOKS);
  const script = `pm.visualizer.set(${JSON.stringify(table)}, pm.response.json());`;
  // External libraries over https answered inside the test, so no network is needed.
  await page.context().route('https://cdn.example.test/**', (route) =>
    route.request().url().endsWith('.js')
      ? route.fulfill({
          contentType: 'text/javascript',
          body: "window.library = 'thư viện ngoài';",
        })
      : route.fulfill({ contentType: 'text/css', body: 'h1 { text-transform: uppercase; }' }),
  );
  await open(openApp, workspace, `${server.url}/books`, script);
  await visualize(page);
  await expect(inside(page).getByText('thư viện ngoài')).toBeVisible();
  await expect(inside(page).getByRole('heading', { name: 'Sách' })).toHaveCSS(
    'text-transform',
    'uppercase',
  );
  await expect(inside(page).getByRole('cell', { name: 'Số đỏ' })).toBeVisible();
  await expect(inside(page).getByRole('cell', { name: /90,000/ })).toBeVisible();
  await expect(inside(page).getByText('2 cuốn')).toBeVisible();

  await page.evaluate(() => {
    const opened: string[] = [];
    Object.assign(window, { opened, open: (url: string) => void opened.push(url) });
  });
  await inside(page).getByRole('link', { name: 'Xem thêm' }).click();
  await expect
    .poll(() => page.evaluate(() => (window as unknown as { opened: string[] }).opened))
    .toEqual(['https://example.com/sach']);
  // The D3 chart's link is inside SVG.
  await inside(page).getByText('Cột một').click();
  await expect
    .poll(() => page.evaluate(() => (window as unknown as { opened: string[] }).opened))
    .toEqual(['https://example.com/sach', 'https://example.com/cot']);
  await expect(page.getByText('Opened the link in your browser').first()).toBeVisible();

  await page.getByRole('button', { name: 'Save as HTML file…' }).click();
  const path = join(bridge.folder, 'sach.html');
  const dialog = page.getByRole('dialog', { name: 'Save visualizer page' });
  await dialog.getByRole('textbox').fill(path);
  await page.keyboard.press('Enter');
  await expect(page.getByText('Visualizer page saved')).toBeVisible();
  expect(await readFile(path, 'utf8')).toContain('Số đỏ');
  const saved = await page.context().newPage();
  await saved.goto(pathToFileURL(path).href);
  await expect(saved.getByRole('cell', { name: 'Tắt đèn' })).toBeVisible();
  await saved.close();

  // The corner message is covering the button. Move the mouse away so it closes itself.
  await page.mouse.move(2, 2);
  const notices = page.getByRole('region', { name: 'Notifications' });
  await expect(notices.getByRole('button', { name: 'Close' })).toHaveCount(0, { timeout: 10_000 });
  await page.getByRole('button', { name: 'Open in its own tab' }).click();
  await expect(page.getByRole('tab', { name: 'Visualize · Sách', selected: true })).toBeVisible();
  await expect(inside(page).getByRole('cell', { name: 'Số đỏ' })).toBeVisible();
});

test('rerunning tests changes the open page to the new script', async ({
  openApp,
  server,
  workspace,
}) => {
  server.files.set('/books', BOOKS);
  const show = (name: string) => `pm.visualizer.set('<h1>{{ten}}</h1>', { ten: '${name}' });`;
  const page = await open(openApp, workspace, `${server.url}/books`, show('một'));
  await visualize(page);
  await expect(inside(page).getByRole('heading')).toHaveText('một');
  await page.getByRole('button', { name: 'Open in its own tab' }).click();
  await expect(inside(page).getByRole('heading')).toHaveText('một');

  const tabs = page.getByRole('tablist', { name: 'Tabs' });
  await tabs.getByRole('tab', { name: /^(GET )?Sách/ }).click();
  await tab(page, 'Request sections', /Scripts/).click();
  await tab(page, 'When to run', /Post-response/).click();
  await page.locator('.cm-content').filter({ visible: true }).first().click();
  await page.keyboard.press('Meta+a');
  await page.keyboard.insertText(show('hai'));
  await page.keyboard.press('Meta+Shift+P');
  await expect(page.getByRole('dialog')).toBeVisible();
  await page.keyboard.insertText('Rerun tests');
  await page.getByRole('option', { name: /Rerun tests/ }).click();

  await expect(inside(page).getByRole('heading')).toHaveText('hai');
  await tabs.getByRole('tab', { name: /Visualize · Sách/ }).click();
  await expect(inside(page).getByRole('heading')).toHaveText('hai');
  expect(server.received).toHaveLength(1);
});

/** One line per built-in function, plus one function the user sends. */
const helpers = `
<ul>
<li>{{#if (and (eq n 7) (gt n 3) (not (lt n 3)))}}so được{{/if}}</li>
<li>{{#eq word "sách"}}khối đúng{{else}}khối sai{{/eq}}</li>
<li>{{#gt 1 n}}khối sai{{else}}khối ngược{{/gt}}</li>
<li>tính {{add n 1}} {{sub n 1}} {{mul n 2}} {{div n 2}} {{mod n 4}} {{round (div n 3) 2}}</li>
<li>số {{number big 1}}</li>
<li>ngày {{date day "short"}}</li>
<li>{{json small}}</li>
<li>{{join list}} ({{length list}} và {{length small}})</li>
<li>{{shout word}}</li>
<li>trường trùng tên hàm: {{length}} {{date}}</li>
</ul>`;

test('built-in helpers and sent helpers of a Handlebars template run right', async ({
  openApp,
  server,
  workspace,
}) => {
  server.files.set('/books', BOOKS);
  const data = {
    n: 7,
    word: 'sách',
    big: 1234567.25,
    day: '2026-03-05T08:30:00',
    small: { a: 1 },
    list: ['x', 'y'],
    length: 'dài',
    date: 'hôm nay',
  };
  const script = `pm.visualizer.set(${JSON.stringify(helpers)}, ${JSON.stringify(data)}, {
    helpers: { shout: "(text) => text.toUpperCase()" },
  });`;
  const page = await open(openApp, workspace, `${server.url}/books`, script);
  await visualize(page);
  await expect(inside(page).getByRole('listitem')).toHaveText([
    'so được',
    'khối đúng',
    'khối ngược',
    'tính 8 6 14 3.5 3 2.33',
    'số 1,234,567.3',
    /ngày .*3\/5\/26/,
    /\{\s*"a": 1\s*\}/,
    'x, y (2 và 1)',
    'SÁCH',
    'trường trùng tên hàm: dài hôm nay',
  ]);
});

/** Every way the page could try to leave its frame. */
const probe = `
<ul></ul>
<form action="{{{server}}}/form"><button>Gửi form</button></form>
<button type="button" id="leave">Đi chỗ khác</button>
<button type="button" id="rewrite">Tự viết lại trang</button>
<script>
const say = (name, value) => {
  const line = document.createElement('li');
  line.textContent = name + ': ' + value;
  document.querySelector('ul').append(line);
};
const attempt = async (name, run) => {
  try { say(name, 'GOT THROUGH ' + (await run())); } catch { say(name, 'blocked'); }
};
document.getElementById('leave').onclick = () => { location.href = '{{{server}}}/leave'; };
// A new page built by this one could reach the network if this page's policy did not carry over.
document.getElementById('rewrite').onclick = () => {
  const next = '<p>new page</p><scr' + 'ipt>fetch("{{{server}}}/rewritten", { mode: "no-cors" })</scr' + 'ipt>';
  location.href = 'data:text/html;charset=utf-8,' + encodeURIComponent(next);
};
(async () => {
  await attempt('parent', () => parent.document.body.innerText);
  await attempt('localStorage', () => localStorage.length);
  await attempt('sessionStorage', () => sessionStorage.getItem('token'));
  await attempt('cookie', () => document.cookie);
  await attempt('rpc', async () => (await fetch(new URL('/rpc', location.href), { method: 'POST' })).status);
  await attempt('blob', async () => (await fetch(new URL('/blob/response/1', location.href))).status);
  await attempt('server', async () => (await fetch('{{{server}}}/fetch')).status);
  await attempt('popup', () => {
    if (window.open('{{{server}}}/popup')) return 'opened';
    throw new Error();
  });
  try { top.location.href = '{{{server}}}/top'; } catch {}
  // Open a link the user never clicked: post the message, set up a channel, click it itself.
  const unasked = '{{{server}}}/unasked';
  window.focus();
  parent.postMessage({ s1post: 'visualizer', open: unasked }, '*');
  const channel = new MessageChannel();
  parent.postMessage({ s1post: 'visualizer' }, '*', [channel.port2]);
  channel.port1.postMessage({ open: unasked });
  const link = document.body.appendChild(document.createElement('a'));
  link.href = unasked;
  link.click();
  say('address', location.href + ' ' + document.referrer);
})();
</script>`;

test('the displayed page cannot get out of its frame', async ({ openApp, server, workspace }) => {
  server.files.set('/books', BOOKS);
  const script = `pm.visualizer.set(${JSON.stringify(probe)}, { server: ${JSON.stringify(server.url)} });`;
  const page = await open(openApp, workspace, `${server.url}/books`, script);
  const address = page.url();
  await page.evaluate(() => {
    const opened: string[] = [];
    Object.assign(window, { opened, open: (url: string) => void opened.push(url) });
  });
  await visualize(page);
  const lines = inside(page).getByRole('listitem');
  await expect(lines.filter({ hasText: 'address:' })).toBeVisible();
  await expect(lines).toContainText([
    'parent: blocked',
    'localStorage: blocked',
    'sessionStorage: blocked',
    'cookie: blocked',
    'rpc: blocked',
    'blob: blocked',
    'server: blocked',
    'popup: blocked',
    'address:',
  ]);
  const token = new URLSearchParams(new URL(address).hash.slice(1)).get('token') ?? 'token=';
  await expect(lines.filter({ hasText: 'address:' })).not.toContainText(token);
  await expect(inside(page).getByRole('alert').first()).toContainText(
    'The visualizer page was blocked from doing something',
  );

  await inside(page).getByRole('button', { name: 'Gửi form' }).click();
  await inside(page).getByRole('button', { name: 'Đi chỗ khác' }).click();
  await page.getByRole('button', { name: 'Reload page' }).click();
  await inside(page).getByRole('button', { name: 'Tự viết lại trang' }).click();
  // Waits long enough for a leaking request to reach the server.
  await page.waitForTimeout(1000);
  expect(server.received.map(({ path }) => path)).toEqual(['/books']);
  expect(page.url()).toBe(address);
  expect(page.context().pages()).toHaveLength(1);
  expect(await page.evaluate(() => (window as unknown as { opened: string[] }).opened)).toEqual([]);
});

test('render a response as a table in one press, and a broken template points at the line', async ({
  openApp,
  server,
  workspace,
}) => {
  server.files.set('/books', BOOKS);
  const page = await open(openApp, workspace, `${server.url}/books`, '');
  await expect(page.getByRole('img', { name: '200' }).or(page.getByText('200'))).not.toHaveCount(0);
  await page.getByRole('button', { name: 'More actions for the response' }).click();
  await page.getByRole('menuitem', { name: 'Render the response as a table' }).click();
  await expect(page.getByRole('button', { name: 'Visualize', exact: true })).toHaveAttribute(
    'aria-pressed',
    'true',
  );
  await expect(inside(page).getByRole('columnheader', { name: 'price' })).toBeVisible();
  await expect(inside(page).getByRole('cell', { name: '70000' })).toBeVisible();
  expect(server.received).toHaveLength(1);

  // The snippet in the "Insert snippet" menu runs as written.
  await tab(page, 'Request sections', /Scripts/).click();
  await tab(page, 'When to run', /Post-response/).click();
  const editor = page.locator('.cm-content').filter({ visible: true }).first();
  await editor.click();
  await page.keyboard.press('Meta+a');
  await page.keyboard.press('Backspace');
  await page.getByRole('combobox', { name: 'Insert snippet' }).click();
  await page.getByRole('option', { name: 'Render the response as a table' }).click();
  await page.getByRole('button', { name: 'Send', exact: true }).click();
  await visualize(page);
  await expect(inside(page).getByRole('rowheader', { name: 'items' })).toBeVisible();

  await editor.click();
  await page.keyboard.press('Meta+a');
  await page.keyboard.insertText("pm.visualizer.set('<p>\\n{{#each items}}', { items: [] });");
  await page.getByRole('button', { name: 'Send', exact: true }).click();
  await expect(inside(page).getByRole('alert')).toContainText(
    'The Handlebars template has an error',
  );
  await expect(inside(page).getByRole('alert')).toContainText('Template line 2');
});
