import type { Page } from '@playwright/test';
import { blankCollection, blankRequest } from '../../src/state/blank';
import { a11yProblems } from './a11yRules';
import { Agent } from './agentClient';
import { expect, type TestWorkspace, test } from './app';
import { startBridge } from './bridge';

const TOOLS = [
  'workspace',
  'guide',
  'find',
  'read',
  'variables',
  'list_results',
  'read_result',
  'create',
  'edit',
  'move',
  'delete',
  'replace_text',
  'set_variables',
  'send_request',
  'run_tests',
  'settings',
  'undo',
];

async function shop(workspace: TestWorkspace, url: string) {
  const parent = await workspace.add({ kind: 'collection', ...blankCollection('Shop') });
  const get = await workspace.add(
    { kind: 'request', ...blankRequest({ name: 'Get orders', url: `${url}/orders` }) },
    { parent },
  );
  const post = await workspace.add(
    {
      kind: 'request',
      ...blankRequest({ name: 'Create order', method: 'POST', url: `${url}/orders` }),
    },
    { parent },
  );
  return { parent, get, post };
}

const dialog = (page: Page, name: RegExp) => page.getByRole('dialog', { name });
const answer = (page: Page, name: string) =>
  page.getByRole('dialog').getByRole('button', { name, exact: true }).click();

async function connect(page: Page, agent: Agent) {
  const found = agent.call('find');
  await dialog(page, /Let Test agent work/).waitFor();
  await answer(page, 'Ask before changes');
  expect((await found).isError).toBe(false);
}

async function revision(agent: Agent, id: string): Promise<string> {
  const read = await agent.call('read', { ids: [id] });
  return (read.data.items as { revision: string }[])[0]?.revision ?? '';
}

const rename = (id: string, at: string, name: string) => ({
  changes: [{ id, revision: at, patch: [{ op: 'add', path: '/name', value: name }] }],
});

test('both generations of the protocol list the same tools and read', async ({
  openApp,
  workspace,
  bridge,
  server,
}) => {
  await shop(workspace, server.url);
  const page = await openApp();
  const old = new Agent(bridge.folder, workspace.path, '2025-06-18');
  const next = new Agent(bridge.folder, workspace.path, '2026-07-28');
  expect((await old.open()).protocolVersion).toBe('2025-06-18');
  expect((await next.open()).supportedVersions).toContain('2026-07-28');
  expect(await old.tools()).toEqual(TOOLS);
  expect(await next.tools()).toEqual(TOOLS);
  await connect(page, old);
  const found = await next.call('find', { query: 'POST /orders' });
  expect(found.data.total).toBe(1);
  old.close();
  next.close();
});

test('an agent connects, edits after a yes, and the open tab follows without losing typed text', async ({
  openApp,
  workspace,
  bridge,
  server,
}) => {
  const { get } = await shop(workspace, server.url);
  const page = await openApp();
  await page.getByRole('treeitem', { name: /Shop/ }).click();
  await page.getByRole('treeitem', { name: /Get orders/ }).dblclick();
  // The user is typing a description and has not saved it.
  await page.getByRole('tab', { name: /^Docs/ }).click();
  await page.getByRole('button', { name: 'Write docs' }).click();
  const docs = page.getByRole('textbox', { name: 'Docs' });
  await docs.fill('my own note');
  await expect(page.getByRole('button', { name: 'Save', exact: true })).toBeEnabled();
  const agent = new Agent(bridge.folder, workspace.path);
  await agent.open();
  await connect(page, agent);

  const edited = agent.call('edit', rename(get, await revision(agent, get), 'List orders'));
  const asked = dialog(page, /Test agent wants to change the workspace/);
  await expect(asked).toContainText('Get orders');
  await expect(asked).toContainText('List orders');
  expect(await a11yProblems(page)).toEqual([]);
  await answer(page, 'Allow edits for this turn');
  expect((await edited).isError).toBe(false);
  await expect(page.getByRole('treeitem', { name: /List orders/ })).toBeVisible();

  const header = await agent.call('edit', {
    changes: [
      {
        id: get,
        revision: await revision(agent, get),
        patch: [{ op: 'add', path: '/headers', value: [{ name: 'X-Agent', value: 'yes' }] }],
      },
    ],
  });
  expect(header.isError).toBe(false);
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await expect(docs).toContainText('my own note');
  await page.keyboard.press('Meta+k');
  await page.keyboard.type('Open agent activity');
  await page.keyboard.press('Enter');
  const activity = page.getByRole('region', { name: 'Agent activity' });
  await expect(activity.getByText('Edited List orders').first()).toBeVisible();
  expect(await a11yProblems(page)).toEqual([]);
  await activity.getByRole('button', { name: 'Undo turn' }).click();
  await expect(page.getByRole('treeitem', { name: /Get orders/ })).toBeVisible();
  await expect(activity.getByText('Undone').first()).toBeVisible();
  agent.close();
});

test('a send that changes data reaches the server only after a yes, once', async ({
  openApp,
  workspace,
  bridge,
  server,
}) => {
  const { post } = await shop(workspace, server.url);
  const page = await openApp();
  const agent = new Agent(bridge.folder, workspace.path);
  await agent.open();
  await connect(page, agent);

  const denied = agent.call('send_request', { id: post });
  await expect(dialog(page, /wants to send a request/)).toContainText(`POST ${server.url}/orders`);
  expect(server.received).toHaveLength(0);
  await answer(page, 'Deny');
  expect((await denied).text).toContain('did not allow');
  expect(server.received).toHaveLength(0);

  const allowed = agent.call('send_request', { id: post });
  await answer(page, 'Allow');
  expect((await allowed).isError).toBe(false);
  expect(server.received).toHaveLength(1);
  agent.close();
});

test('stopping, cancelling or losing the agent closes its question and sends nothing', async ({
  openApp,
  workspace,
  bridge,
  server,
}) => {
  const { post } = await shop(workspace, server.url);
  const page = await openApp();
  const agent = new Agent(bridge.folder, workspace.path);
  await agent.open();
  await connect(page, agent);
  void agent.call('send_request', { id: post });
  await dialog(page, /wants to send a request/).waitFor();
  agent.kill();
  await expect(page.getByRole('dialog')).toHaveCount(0);

  const second = new Agent(bridge.folder, workspace.path);
  await second.open();
  const stopped = second.call('send_request', { id: post });
  await dialog(page, /wants to send a request/).waitFor();
  await bridge.call('agent.stop', {}, workspace.id);
  await expect(page.getByRole('dialog')).toHaveCount(0);
  expect((await stopped).text).toContain('stopped');
  expect(server.received).toHaveLength(0);
  second.close();
});

test('with the app closed only reading works, and the next call finds the app again', async ({
  workspace,
  bridge,
  server,
}) => {
  const { post } = await shop(workspace, server.url);
  const kept = bridge.folder;
  // Killed rather than stopped, which would remove the folder holding the workspace.
  await bridge.kill();
  const agent = new Agent(kept, workspace.path, '2026-07-28', true);
  await agent.open();
  expect((await agent.call('find', { query: 'order' })).data.total).toBe(2);
  const sent = await agent.call('send_request', { id: post });
  expect(sent.isError).toBe(true);
  expect(server.received).toHaveLength(0);

  const back = await startBridge(kept);
  await back.call('workspace.open', { path: workspace.path });
  // Nobody has a window on it, so the question to connect cannot be shown and nothing is remembered.
  expect((await agent.call('find')).isError).toBe(false);
  agent.close();
  await back.stop();
});

test('a client that can ask is asked when the app is closed', async ({
  openApp,
  workspace,
  bridge,
  server,
}) => {
  const { post } = await shop(workspace, server.url);
  const page = await openApp();
  const first = new Agent(bridge.folder, workspace.path);
  await first.open();
  await connect(page, first);
  first.close();
  await page.goto('about:blank');
  await bridge.kill();

  for (const generation of ['2025-06-18', '2026-07-28'] as const) {
    const agent = new Agent(bridge.folder, workspace.path, generation, true);
    await agent.open();
    agent.accept = false;
    expect((await agent.call('send_request', { id: post })).isError).toBe(true);
    agent.accept = true;
    expect((await agent.call('send_request', { id: post })).isError).toBe(false);
    expect(agent.asked.join()).toContain('POST');
    agent.close();
  }
  expect(server.received).toHaveLength(2);
});

test('the Agents page gives the commands to copy, and turning agents off closes the door', async ({
  openApp,
  bridge,
  workspace,
  server,
}) => {
  await shop(workspace, server.url);
  const page = await openApp();
  await page.keyboard.press('Meta+k');
  await page.keyboard.type('Connect an agent');
  await page.keyboard.press('Enter');
  await expect(page.getByText(/claude mcp add --scope user apivo -- .* mcp/)).toBeVisible();
  await expect(page.getByText(/codex mcp add apivo/)).toBeVisible();
  expect(await a11yProblems(page)).toEqual([]);
  await page.setViewportSize({ width: 900, height: 800 });
  expect(await a11yProblems(page)).toEqual([]);

  const isListening = async () => {
    const agent = new Agent(bridge.folder, workspace.path);
    await agent.open();
    const told = await agent.call('workspace');
    agent.close();
    return !told.isError;
  };
  expect(await isListening()).toBe(true);
  await page.getByRole('switch', { name: 'Let AI agents use the app' }).click();
  await expect(page.getByText('Connected agents')).toHaveCount(0);
  // The setting is written a moment after the switch moves.
  await expect.poll(isListening).toBe(false);
});
