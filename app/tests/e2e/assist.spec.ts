import { mkdir, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import type { Locator, Page } from '@playwright/test';
import { blankCollection, blankField, blankRequest } from '../../src/state/blank';
import { a11yProblems } from './a11yRules';
import { expect, type TestWorkspace } from './app';
import type { Bridge } from './bridge';
import { answerInChat, conversation, field, test } from './chatSteps';

const chat = (page: Page) => page.getByRole('complementary', { name: 'AI chat' });
const address = (page: Page) =>
  page.getByRole('combobox', { name: 'URL' }).filter({ visible: true });

/** How agents of this workspace start from now on. */
async function agentOptions(bridge: Bridge, workspace: TestWorkspace, options: object) {
  const home = join(bridge.folder, 'data/agents/work', workspace.id);
  await mkdir(home, { recursive: true });
  await writeFile(join(home, 'fake-agent.json'), JSON.stringify(options));
}

interface Reply {
  to: string;
  steps: string[];
}

/** Answers the fake agent gives to what an app button wrote. */
const agentSays = (bridge: Bridge, workspace: TestWorkspace, ...replies: Reply[]) =>
  agentOptions(bridge, workspace, { replies });

const call = (tool: string, args: unknown) => `call ${tool} ${JSON.stringify(args)}`;

async function shop(workspace: TestWorkspace, url: string, path = '/needs-header') {
  const parent = await workspace.add({ kind: 'collection', ...blankCollection('Shop') });
  const get = await workspace.add(
    { kind: 'request', ...blankRequest({ name: 'Get total', url: `${url}${path}` }) },
    { parent },
  );
  return { parent, get };
}

/** Opens the request and sends it, so there is a response and the address is one the user sends to. */
async function sent(page: Page, status: RegExp): Promise<void> {
  await page.getByRole('treeitem', { name: /Shop/ }).click();
  await page.getByRole('treeitem', { name: /Get total/ }).click();
  await send(page);
  await expect(page.getByText(status).first()).toBeVisible();
}

async function fromMenu(page: Page, name: string): Promise<Locator> {
  await page.getByRole('button', { name: 'Other ways to send' }).click();
  await page.getByRole('menuitem', { name }).click();
  return chat(page);
}

const send = (page: Page) =>
  page.getByTestId('editor').getByRole('button', { name: 'Send', exact: true }).click();

const count = (received: { path: string }[], path: string) =>
  received.filter((one) => one.path === path).length;

test('the Send menu gets a successful response, within six sends', async ({
  openApp,
  workspace,
  server,
  bridge,
}) => {
  const { get } = await shop(workspace, server.url);
  const header = blankField({ name: 'x-shop', value: '1' });
  const { revision } = await workspace.call('item.read', { id: get });
  const patch = [{ op: 'add', path: '/headers/-', value: header }];
  const send = call('send_request', { id: get });
  await agentSays(bridge, workspace, {
    to: 'Get a successful response',
    steps: [
      send,
      call('edit', { changes: [{ id: get, revision, patch }] }),
      ...Array.from({ length: 7 }, () => send),
      'say Done.',
    ],
  });
  const page = await openApp();
  await sent(page, /401/);
  const before = count(server.received, '/needs-header');

  await page.getByRole('button', { name: 'Other ways to send' }).click();
  await expect(page.getByRole('menuitem')).toHaveText([
    'Get a successful response',
    'Visualize response',
    'Write tests',
    'Debug request',
    'Explore API capabilities',
    /^Send and save the response to a file…/,
  ]);
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('Enter');

  const panel = chat(page);
  await answerInChat(panel, 'Ask before changes');
  await expect(conversation(panel)).toContainText('Up to 6 sends');
  // The change the agent proposes is asked about, like any other.
  await answerInChat(panel, 'Allow');
  await expect(conversation(panel)).toContainText('Done.');
  expect(count(server.received, '/needs-header') - before).toBe(6);
  await expect(page.getByRole('tabpanel').getByText('"total"')).toBeVisible();
  await expect(page.getByText(/200 OK/).first()).toBeVisible();
});

test('a user who moved on gets a button instead of a jump', async ({
  openApp,
  workspace,
  server,
  bridge,
}) => {
  const { parent, get } = await shop(workspace, server.url, '/books');
  await workspace.add(
    { kind: 'request', ...blankRequest({ name: 'Other', url: `${server.url}/echo` }) },
    { parent },
  );
  await agentSays(bridge, workspace, {
    to: 'Debug the request',
    steps: ['sleep 1500', call('send_request', { id: get }), 'say Looked.'],
  });
  const page = await openApp();
  await sent(page, /200 OK/);
  const panel = await fromMenu(page, 'Debug request');
  await expect(conversation(panel)).toContainText('Up to 2 sends');
  await page.getByRole('treeitem', { name: /Other/ }).click();
  await answerInChat(panel, 'Ask before changes');
  await expect(conversation(panel)).toContainText('Looked.');
  await expect(address(page)).toContainText('/echo');
  await panel.getByRole('button', { name: 'Show result' }).click();
  await expect(address(page)).toContainText('/books');
});

test('the response is drawn and tested where it is, without sending it again', async ({
  openApp,
  workspace,
  server,
  bridge,
}) => {
  const { get } = await shop(workspace, server.url, '/books');
  const drawn = "pm.visualizer.set('<h1>Books {{total}}</h1>', pm.response.json());";
  const tested =
    "pm.test('total is a number', () => pm.expect(pm.response.json().total).to.be.a('number'));";
  await agentSays(
    bridge,
    workspace,
    { to: 'Visualize the response', steps: [`script ${get} ${drawn}`, 'say Drawn.'] },
    { to: 'Write tests for', steps: [`script ${get} ${tested}`, 'say Tested.'] },
  );
  const page = await openApp();
  await sent(page, /200 OK/);
  const before = count(server.received, '/books');

  const panel = await fromMenu(page, 'Visualize response');
  await answerInChat(panel, 'Ask before changes');
  await answerInChat(panel, 'Allow');
  await expect(conversation(panel)).toContainText('Drawn.');
  await expect(page.getByRole('button', { name: 'Visualize', exact: true })).toHaveAttribute(
    'aria-pressed',
    'true',
  );
  await expect(
    page.frameLocator('iframe').getByRole('heading', { name: 'Books 24' }),
  ).toBeVisible();

  await fromMenu(page, 'Write tests');
  await answerInChat(panel, 'Allow');
  await expect(conversation(panel)).toContainText('Tested.');
  await expect(page.getByText('total is a number')).toBeVisible();
  expect(count(server.received, '/books')).toBe(before);
});

test('with history off, what the agent got is still shown', async ({
  openApp,
  workspace,
  server,
  bridge,
}) => {
  const { get } = await shop(workspace, server.url, '/stock');
  const { settings } = { settings: await workspace.call('settings.get') };
  settings.history.enabled = false;
  await workspace.call('settings.set', { settings });
  await agentSays(bridge, workspace, {
    to: 'Debug the request',
    steps: [call('send_request', { id: get }), 'say Looked.'],
  });
  const page = await openApp();
  await sent(page, /200 OK/);
  await expect(page.getByRole('tabpanel').getByText('Vừa kiểm kho')).toBeVisible();
  const panel = await fromMenu(page, 'Debug request');
  await answerInChat(panel, 'Ask before changes');
  await expect(conversation(panel)).toContainText('Looked.');
  await expect(page.getByRole('tabpanel').getByText('Đang bán chạy')).toBeVisible();
});

test('exploring only reads, whatever the agent tries', async ({
  openApp,
  workspace,
  server,
  bridge,
}) => {
  const { parent, get } = await shop(workspace, server.url, '/books');
  const post = await workspace.add(
    {
      kind: 'request',
      ...blankRequest({ name: 'Add book', method: 'POST', url: `${server.url}/books` }),
    },
    { parent },
  );
  const { revision } = await workspace.call('item.read', { id: get });
  const patch = [{ op: 'add', path: '/name', value: 'Renamed' }];
  await agentSays(bridge, workspace, {
    to: 'Explore what the API',
    steps: [
      call('send_request', { id: post }),
      call('edit', { changes: [{ id: get, revision, patch }] }),
      'say Explored.',
    ],
  });
  const page = await openApp();
  await sent(page, /200 OK/);
  const before = server.received.length;
  const panel = await fromMenu(page, 'Explore API capabilities');
  await answerInChat(panel, 'Ask before changes');
  await expect(conversation(panel)).toContainText('Read-only requests, up to 10');
  await expect(conversation(panel)).toContainText('Explored.');
  expect(server.received.length).toBe(before);
  const { doc } = await workspace.call('item.read', { id: get });
  expect(doc.name).toBe('Get total');
});

test('a request in no collection is saved first, or nothing is asked', async ({ openApp }) => {
  const page = await openApp();
  await page.keyboard.press('Meta+t');
  await address(page).fill('https://shop.test/pets');
  await page.keyboard.press('Escape');
  const panel = await fromMenu(page, 'Debug request');
  const asked = page.getByRole('dialog', { name: 'Save request' });
  await expect(asked).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(asked).toBeHidden();
  await expect(panel).toBeHidden();
});

test('an error, a failed send and failed tests each have their Ask AI', async ({
  openApp,
  workspace,
  server,
  bridge,
}) => {
  const { parent } = await shop(workspace, server.url, '/error');
  const script = "pm.test('is fine', () => pm.response.to.have.status(200));";
  await workspace.add(
    {
      kind: 'request',
      ...blankRequest({
        name: 'Checked',
        url: `${server.url}/books?x`,
        scripts: { beforeRequest: '', afterResponse: script.replace('200', '201') },
      }),
    },
    { parent },
  );
  await workspace.add(
    { kind: 'request', ...blankRequest({ name: 'Nobody home', url: 'http://127.0.0.1:1/' }) },
    { parent },
  );
  await agentSays(
    bridge,
    workspace,
    { to: 'Debug the request', steps: ['say Looked.'] },
    { to: 'These tests of', steps: ['say Judged.'] },
  );
  const page = await openApp();
  await sent(page, /500/);
  const ask = page.getByRole('button', { name: 'Ask AI', exact: true });
  await ask.click();
  const panel = chat(page);
  await expect(conversation(panel)).toContainText('Debug the request "Get total"');
  await expect(conversation(panel)).toContainText('Looked.');
  const attached = conversation(panel).getByRole('list', { name: 'Attached' }).last();
  await expect(attached.getByRole('listitem')).toHaveText([/Get total$/, 'GET Get total 500']);

  await page.getByRole('treeitem', { name: /Nobody home/ }).click();
  await send(page);
  await ask.click();
  await expect(conversation(panel)).toContainText('Debug the request "Nobody home"');

  await page.getByRole('treeitem', { name: /Checked/ }).click();
  await send(page);
  await page.getByRole('tab', { name: /^Test results/ }).click();
  await page.getByRole('tabpanel').getByRole('button', { name: 'Ask AI' }).click();
  await expect(conversation(panel)).toContainText('failed: "is fine"');
  await expect(conversation(panel)).toContainText('Judged.');
});

test('turned off, the buttons go and the chat stays', async ({ openApp, workspace, server }) => {
  await shop(workspace, server.url, '/error');
  const page = await openApp();
  await sent(page, /500/);
  const ask = page.getByRole('button', { name: 'Ask AI', exact: true });
  await expect(ask).toBeVisible();
  const agents = { enabled: true, keepDays: 90, quickActions: false };
  await workspace.call('settings.change', { change: { agents } });
  await expect(ask).toHaveCount(0);
  await page.getByRole('button', { name: 'Other ways to send' }).click();
  await expect(page.getByRole('menuitem')).toHaveText([/^Send and save/]);
  await page.keyboard.press('Escape');
  await page.keyboard.press('ControlOrMeta+Alt+KeyI');
  await expect(chat(page)).toBeVisible();
});

test('an agent that is not connected keeps the question, and its limits', async ({
  openApp,
  workspace,
  server,
  bridge,
}) => {
  await shop(workspace, server.url, '/books');
  await agentOptions(bridge, workspace, { signIn: true });
  const page = await openApp();
  await sent(page, /200 OK/);
  const panel = await fromMenu(page, 'Debug request');
  await expect(field(panel)).toHaveValue(/^Debug the request "Get total"/);
  await agentSays(bridge, workspace, { to: 'Debug the request', steps: ['say Now.'] });
  await panel.getByRole('button', { name: 'Try again' }).click();
  await field(panel).press('Enter');
  await expect(conversation(panel)).toContainText('Now.');
  await expect(conversation(panel)).toContainText('Up to 2 sends');
});

test('failed rows of a run are handed over with the run', async ({
  openApp,
  workspace,
  server,
  bridge,
}) => {
  const { parent } = await shop(workspace, server.url, '/error');
  const script = "pm.test('is fine', () => pm.response.to.have.status(200));";
  await workspace.add(
    {
      kind: 'request',
      ...blankRequest({
        name: 'Checked',
        url: `${server.url}/error?x`,
        scripts: { beforeRequest: '', afterResponse: script },
      }),
    },
    { parent },
  );
  await agentSays(
    bridge,
    workspace,
    { to: 'Some requests failed', steps: ['say Grouped.'] },
    { to: 'the request "Checked"', steps: ['say Found.'] },
  );
  const page = await openApp();
  await page.getByRole('treeitem', { name: /Shop/ }).click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Run…' }).click();
  await page.getByRole('button', { name: 'Run 2 requests' }).click();
  await page.getByRole('button', { name: /^Ask AI about 1 failure/ }).click();
  const panel = chat(page);
  await expect(conversation(panel)).toContainText('Grouped.');
  await expect(conversation(panel)).toContainText('Up to 3 sends');
  await expect(conversation(panel).getByRole('list', { name: 'Attached' })).toContainText('Shop');

  await page
    .getByRole('listbox', { name: 'Results by request' })
    .getByRole('option', { name: /Checked/ })
    .click();
  await page
    .getByRole('region', { name: 'Details of the selected row' })
    .getByRole('button', { name: 'Ask AI' })
    .click();
  await expect(conversation(panel)).toContainText('the request "Checked" (item "1") failed');
  await expect(conversation(panel)).toContainText('Found.');
});

test('the menu and what it starts work by keyboard and stay readable', async ({
  openApp,
  workspace,
  server,
  bridge,
}) => {
  await shop(workspace, server.url, '/error');
  await agentSays(bridge, workspace, { to: 'Debug the request', steps: ['say Looked.'] });
  const page = await openApp();
  await sent(page, /500/);
  const more = page.getByRole('button', { name: 'Other ways to send' });
  await more.focus();
  await page.keyboard.press('Enter');
  const item = page.getByRole('menuitem', { name: 'Debug request' });
  while (!(await item.evaluate((node) => node === document.activeElement))) {
    await page.keyboard.press('ArrowDown');
  }
  for (const colorScheme of ['light', 'dark'] as const) {
    await page.emulateMedia({ colorScheme });
    await expect.poll(() => a11yProblems(page), colorScheme).toEqual([]);
  }
  await page.keyboard.press('Enter');
  await expect(conversation(chat(page))).toContainText('Looked.');
  for (const colorScheme of ['light', 'dark'] as const) {
    await page.emulateMedia({ colorScheme });
    for (const width of [1440, 900]) {
      await page.setViewportSize({ width, height: 800 });
      await expect.poll(() => a11yProblems(page), `${colorScheme} ${width}`).toEqual([]);
      await expect(page.getByRole('button', { name: 'Ask AI' })).toBeInViewport({ ratio: 1 });
    }
  }
});
