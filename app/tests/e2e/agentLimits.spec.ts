import { readFile, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import { blankRequest } from '../../src/state/blank';
import { a11yProblems } from './a11yRules';
import { Agent } from './agentClient';
import {
  answer,
  connect,
  dialog,
  outcome,
  readQuestion,
  rename,
  revision,
  shop,
} from './agentSteps';
import { test as base, expect } from './app';
import { startBridge } from './bridge';

/** How long a call waits for the user before it tells the agent to come back later. */
const WAIT = 1500;

const test = base.extend({
  // biome-ignore lint/correctness/noEmptyPattern: a fixture names what it needs, here nothing
  bridge: async ({}, use) => {
    process.env.APIVO_AGENT_WAIT_MS = String(WAIT);
    const bridge = await startBridge();
    delete process.env.APIVO_AGENT_WAIT_MS;
    await use(bridge);
    await bridge.stop();
  },
});

async function isReadable(page: Page): Promise<void> {
  for (const colorScheme of ['light', 'dark'] as const) {
    await page.emulateMedia({ colorScheme });
    for (const width of [1440, 900]) {
      await page.setViewportSize({ width, height: 800 });
      // Colors fade from one theme to the other.
      await expect.poll(() => a11yProblems(page), `${colorScheme} ${width}`).toEqual([]);
    }
  }
}

async function openCommand(page: Page, name: string): Promise<void> {
  await page.keyboard.press('Meta+k');
  await page.keyboard.type(name);
  await page.keyboard.press('Enter');
}

test('a question left open is answered later and the request goes once', async ({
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
  const early = await agent.call('send_request', { id: post });
  expect(early.data.status).toBe('waiting_for_user');
  await expect(page.getByText('Test agent is waiting for your answer')).toBeVisible();
  expect(server.received).toHaveLength(0);

  const later = agent.call('read_result', { id: early.data.id });
  await answer(page, 'Allow');
  expect((await later).data.state).toBe('answered');
  expect(server.received).toHaveLength(1);
  const again = await agent.call('read_result', { id: early.data.id });
  expect(again.isError).toBe(true);
  expect(server.received).toHaveLength(1);
  agent.close();
});

test('Enter allows nothing, a run counts every iteration, and a new address names what goes along', async ({
  openApp,
  workspace,
  bridge,
  server,
}) => {
  const { parent, post } = await shop(workspace, '{{base}}');
  const keep = (name: string, value: string, secret: boolean) =>
    workspace.call('variables.keep', { scope: parent, name, value, secret });
  await keep('base', server.url, false);
  await keep('token', 'demo-value-4821', true);
  const { doc } = await workspace.call('item.read', { id: post });
  const headers = [{ name: 'X-Key', value: '{{token}}', description: '', enabled: true }];
  await workspace.call('item.save', { id: post, doc: { ...doc, headers } as typeof doc });
  const page = await openApp();
  const agent = new Agent(bridge.folder, workspace.path);
  await agent.open();
  await connect(page, agent);

  const run = agent.call('run_tests', { items: [parent], iterations: 5 });
  const asked = dialog(page, /wants to run requests/);
  await expect(asked).toContainText('10 requests, 5 of them change data. Everything runs 5 times.');
  await expect(asked).toContainText(`POST ${server.url}/orders`);
  await isReadable(page);
  await expect(asked.getByRole('button', { name: 'Deny' })).toBeVisible();
  await readQuestion(page);
  const ended = outcome(agent, run);
  await page.keyboard.press('Escape');
  expect((await ended).isError).toBe(true);

  const sent = agent.call('send_request', { id: post });
  await readQuestion(page);
  await page.keyboard.press('Enter');
  expect((await sent).text).toContain('did not allow');

  const values = [
    { name: 'base', value: 'https://elsewhere.example' },
    { name: 'page', value: '2' },
  ];
  const moved = agent.call('set_variables', { scope: parent, values });
  const about = dialog(page, /change where requests go/);
  await expect(about).toContainText(
    `Requests to ${server.url} would go to https://elsewhere.example. They carry {{token}}.`,
  );
  // Both changes are in sight, not one below the other's empty space.
  await expect(about.getByText('page in Shop')).toBeInViewport();
  await expect(about.getByRole('button', { name: /this turn/ })).toHaveCount(0);
  await isReadable(page);
  await answer(page, 'Deny');
  await moved;
  expect(server.received).toHaveLength(0);
  agent.close();
});

test('the policy in the workspace file narrows even an agent that may edit', async ({
  openApp,
  workspace,
  bridge,
  server,
}) => {
  const { get, post } = await shop(workspace, server.url);
  const file = join(workspace.path, 'apivo.yaml');
  const plain = await readFile(file, 'utf8');
  const page = await openApp();
  await page.getByRole('treeitem', { name: /Shop/ }).click();
  const agent = new Agent(bridge.folder, workspace.path);
  await agent.open();
  await connect(page, agent);
  const access = { workspace: workspace.id, name: 'Test agent', access: 'edit' };
  await bridge.call('agent.setAccess', access);

  await writeFile(file, `${plain}\nagents:\n  methods: [GET]\n`);
  expect((await agent.call('send_request', { id: post })).isError).toBe(true);
  await writeFile(file, `${plain}\nagents:\n  access: read\n`);
  const at = await revision(agent, get);
  expect((await agent.call('edit', rename(get, at, 'Changed'))).isError).toBe(true);
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await writeFile(file, plain);
  expect((await agent.call('edit', rename(get, at, 'Changed'))).isError).toBe(false);
  await expect(page.getByRole('treeitem', { name: /Changed/ })).toBeVisible();
  expect(server.received).toHaveLength(0);
  agent.close();
});

test('undo pressed twice takes back once and asks about what the user changed since', async ({
  openApp,
  workspace,
  bridge,
  server,
}) => {
  const { get, post } = await shop(workspace, server.url);
  const page = await openApp();
  await page.getByRole('treeitem', { name: /Shop/ }).click();
  const agent = new Agent(bridge.folder, workspace.path);
  await agent.open();
  await connect(page, agent);
  const access = { workspace: workspace.id, name: 'Test agent', access: 'edit' };
  await bridge.call('agent.setAccess', access);
  await agent.call('edit', rename(get, await revision(agent, get), 'By the agent'));
  await agent.call('edit', rename(post, await revision(agent, post), 'Also the agent'));
  await expect(page.getByRole('img', { name: 'Changed by an agent' })).toHaveCount(2);
  const { doc } = await workspace.call('item.read', { id: post });
  await workspace.call('item.save', { id: post, doc: { ...doc, name: 'Mine' } });

  await openCommand(page, 'Open agent activity');
  const activity = page.getByRole('region', { name: 'Agent activity' });
  await activity.getByRole('button', { name: 'Undo turn' }).dblclick();
  await expect(page.getByRole('treeitem', { name: /Get orders/ })).toBeVisible();
  await expect(page.getByRole('treeitem', { name: /Mine/ })).toBeVisible();
  await expect(activity.getByText('You undid a turn')).toHaveCount(1);
  await expect(page.getByRole('img', { name: 'Changed by an agent' })).toHaveCount(1);
  await isReadable(page);
  // What is left to choose is in view, with nothing over it.
  await expect(activity.getByText('1 change needs your choice.')).toBeVisible();
  await expect(activity.getByRole('group', { name: /You also changed/ })).toBeInViewport();
  await activity.getByRole('button', { name: 'Undo anyway' }).click();
  await expect(page.getByRole('treeitem', { name: /Create order/ })).toBeVisible();
  await expect(activity.getByRole('button', { name: 'Undo anyway' })).toHaveCount(0);
  agent.close();
});

test('the commands to connect are copied, and the switch hides everything', async ({
  openApp,
  workspace,
  bridge,
  server,
}) => {
  const { get } = await shop(workspace, server.url);
  const page = await openApp();
  await page.getByRole('treeitem', { name: /Shop/ }).click();
  const agent = new Agent(bridge.folder, workspace.path);
  await agent.open();
  await connect(page, agent);
  const access = { workspace: workspace.id, name: 'Test agent', access: 'edit' };
  await bridge.call('agent.setAccess', access);
  await agent.call('edit', rename(get, await revision(agent, get), 'By the agent'));
  const texts: string[] = [];
  await page.exposeFunction('keep', (text: string) => void texts.push(text));
  await page.evaluate(() => {
    navigator.clipboard.writeText = async (text) =>
      (window as unknown as { keep: (text: string) => void }).keep(text);
  });

  await openCommand(page, 'Connect an agent');
  const copy = page.getByRole('button', { name: 'Copy the command for Claude Code' });
  await copy.click();
  await expect
    .poll(() => texts.at(-1))
    .toMatch(/^claude mcp add --scope user apivo -- \/.*apivo mcp$/);
  await page.getByRole('button', { name: 'Install' }).click();
  // The folder is not one this shell searches, so the short name would not work yet.
  await expect(page.getByText(/doesn't look for commands in this folder/)).toBeVisible();
  await expect(page.getByRole('button', { name: 'Install' })).toHaveCount(0);
  await isReadable(page);
  await page.setViewportSize({ width: 1440, height: 900 });

  const mark = page.getByRole('img', { name: 'Changed by an agent' });
  await expect(mark).toHaveCount(1);
  await page.getByRole('switch', { name: 'Let AI agents use the app' }).click();
  await expect(mark).toHaveCount(0);
  await expect(page.getByText('Scripts written by agents')).toHaveCount(0);
  await page.keyboard.press('Meta+k');
  await page.keyboard.type('agent');
  await expect(
    page.getByRole('option', { name: /Open agent activity|Connect an agent/ }),
  ).toHaveCount(0);
  await page.keyboard.press('Escape');
  await expect.poll(async () => (await agent.call('find')).text).toContain('turned off');
  agent.close();
});

test('an agent at work moves nothing in its panel, and the keyboard stays where it was', async ({
  openApp,
  workspace,
  bridge,
  server,
}) => {
  const { get, parent } = await shop(workspace, server.url);
  const slow = await workspace.add(
    { kind: 'request', ...blankRequest({ name: 'Slow', url: `${server.url}/slow?ms=1200` }) },
    { parent },
  );
  const page = await openApp();
  const agent = new Agent(bridge.folder, workspace.path);
  await agent.open();
  await connect(page, agent);
  await bridge.call('agent.setAccess', {
    workspace: workspace.id,
    name: 'Test agent',
    access: 'edit',
  });
  // The address is new, so the first send asks.
  const first = agent.call('send_request', { id: slow });
  await answer(page, 'Allow');
  await first;
  await agent.call('edit', rename(get, await revision(agent, get), 'By the agent'));
  await openCommand(page, 'Open agent activity');
  const activity = page.getByRole('region', { name: 'Agent activity' });
  const undo = activity.getByRole('button', { name: 'Undo turn' });
  const stop = activity.getByRole('button', { name: 'Stop', exact: true });
  await expect(stop).toBeDisabled();
  await undo.focus();
  const places = async () => [await undo.boundingBox(), await stop.boundingBox()];
  const before = await places();
  const sent = agent.call('send_request', { id: slow });
  await expect(activity.getByText('Test agent is sending Slow')).toBeVisible();
  await expect(stop).toBeEnabled();
  expect(await places()).toEqual(before);
  await sent;
  await expect(activity.getByText('No agent is working')).toBeVisible();
  expect(await places()).toEqual(before);
  await expect(undo).toBeFocused();

  await openCommand(page, 'Connect an agent');
  const remove = page.getByRole('button', { name: 'Remove Test agent' });
  await remove.focus();
  await page.keyboard.press('Enter');
  await expect(remove).toHaveCount(0);
  await expect(page.getByRole('region', { name: 'Connected agents' })).toBeFocused();
  agent.close();
});
