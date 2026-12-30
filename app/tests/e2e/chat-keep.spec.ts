import { mkdir, mkdtemp, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import { blankEnvironment } from '../../src/state/blank';
import { shop } from './agentSteps';
import { expect } from './app';
import { type Bridge, startBridge } from './bridge';
import { answerInChat, conversation, openChat, say, test } from './chatSteps';

const flags = ['--agent', join(import.meta.dirname, 'fakeAgent.mjs')];

async function visit(page: Page, bridge: Bridge): Promise<void> {
  await page.goto('about:blank');
  await page.goto(bridge.url);
  await page.getByRole('contentinfo').waitFor();
}

test('a conversation is there after a restart, and can be renamed, removed and brought back', async ({
  page,
}) => {
  const folder = await mkdtemp(join(tmpdir(), 'apivo-e2e-'));
  let bridge = await startBridge(folder, { flags });
  try {
    const path = join(folder, 'shop');
    await bridge.call('workspace.create', { path, name: 'Shop' });
    await bridge.call('state.set', { key: 'lastWorkspace', value: path, app: true });
    await visit(page, bridge);
    await say(await openChat(page), 'say Kept for later.');
    const panel = page.getByRole('complementary', { name: 'AI chat' });
    await expect(conversation(panel)).toContainText('Kept for later.');

    // Which conversation is on screen is stored a moment after it changes.
    await page.waitForTimeout(600);
    await page.goto('about:blank');
    await bridge.stop();
    bridge = await startBridge(folder, { flags });
    await visit(page, bridge);
    if (await panel.isHidden()) await page.keyboard.press('ControlOrMeta+Alt+KeyI');
    await expect(conversation(panel)).toContainText('Kept for later.');
    // The agent takes the conversation up again.
    await say(panel, 'say Carried on.');
    await expect(conversation(panel)).toContainText('Carried on.');

    await panel.getByRole('button', { name: 'History' }).click();
    const history = page.getByRole('dialog', { name: 'History' });
    await history.getByRole('button', { name: /^Rename/ }).click();
    await history.getByRole('textbox').fill('Orders that fail');
    await history.getByRole('textbox').press('Enter');
    await expect(panel.getByRole('heading', { name: 'Orders that fail' })).toBeVisible();
    await history.getByRole('button', { name: 'Delete Orders that fail' }).click();
    await expect(history).toContainText('No conversations yet');
    await expect(conversation(panel)).toBeHidden();
    await page.getByRole('button', { name: 'Undo', exact: true }).click();
    await expect(history).toBeHidden();
    await panel.getByRole('button', { name: 'History' }).click();
    await history.getByRole('button', { name: /^Orders that fail/ }).click();
    await expect(conversation(panel)).toContainText('Carried on.');
  } finally {
    await bridge.stop();
    await rm(folder, { recursive: true, force: true });
  }
});

test('the gear sets what the agent may change, and the item it works on is marked', async ({
  openApp,
  workspace,
  server,
}) => {
  const { get } = await shop(workspace, server.url);
  const page = await openApp();
  await page.getByRole('treeitem', { name: /Shop/ }).click();
  await page.getByRole('treeitem', { name: /Get orders/ }).dblclick();
  const panel = await openChat(page);
  await say(panel, `rename ${get} List orders`);
  await answerInChat(panel, 'Ask before changes');
  await expect(panel.getByRole('button', { name: 'Allow', exact: true })).toBeVisible();
  const working = { name: 'An agent is working on this' };
  await expect(
    page.getByRole('treeitem', { name: /Get orders/ }).getByRole('img', working),
  ).toBeVisible();
  await expect(
    page.getByRole('tab', { name: /Get orders/ }).getByRole('img', working),
  ).toBeVisible();
  await answerInChat(panel, 'Deny');
  await expect(page.getByRole('img', working)).toHaveCount(0);

  await panel.getByRole('button', { name: 'Chat options' }).click();
  const menu = page.getByRole('menu');
  await expect(menu).toContainText('What Codex may change');
  await menu.getByText('Read only').click();
  await say(panel, `rename ${get} List orders`, 'say Tried.');
  await expect(conversation(panel)).toContainText('Tried.');
  await expect(panel.getByRole('button', { name: 'Allow', exact: true })).toBeHidden();
  expect((await workspace.call('item.read', { id: get })).doc.name).toBe('Get orders');
});

test('a script left unreviewed is said so under the turn, and a known secret is named before it goes', async ({
  openApp,
  workspace,
  server,
}) => {
  const { get } = await shop(workspace, server.url);
  const token = { name: 'token', value: null, secret: true, enabled: true, description: '' };
  const environment = await workspace.add({
    kind: 'environment',
    ...blankEnvironment('Local'),
    variables: [token],
  });
  const value = 'made-up-marker-4711';
  await workspace.call('variables.set', { scope: environment, name: 'token', value, secret: true });
  await workspace.call('state.set', { key: 'environment', value: environment });
  const page = await openApp();
  const panel = await openChat(page);
  await say(panel, `script ${get} console.log('after')`);
  await answerInChat(panel, 'Ask before changes');
  await answerInChat(panel, 'Allow');
  await expect(conversation(panel)).toContainText('A script the agent wrote stays sealed');
  await conversation(panel).getByRole('button', { name: 'Review script' }).click();
  await expect(page.getByRole('dialog')).toContainText("console.log('after')");
  await page.keyboard.press('Escape');

  await say(panel, `say Use ${value} now.`);
  const question = page.getByRole('dialog', { name: 'This looks like the value of {{token}}' });
  await question.getByRole('button', { name: 'Send the variable name' }).click();
  await expect(conversation(panel)).toContainText('Use {{token}} now.');
  await expect(conversation(panel)).not.toContainText(value);
});

test('however many settings an agent offers, the send button stays in reach', async ({
  openApp,
  workspace,
  bridge,
}) => {
  const home = join(bridge.folder, 'data/agents/work', workspace.id);
  await mkdir(home, { recursive: true });
  await writeFile(join(home, 'fake-agent.json'), JSON.stringify({ many: true }));
  const page = await openApp();
  await page.setViewportSize({ width: 900, height: 700 });
  const panel = await openChat(page);
  await say(panel, 'say Settings are in.');
  await expect(conversation(panel)).toContainText('Settings are in.');
  await expect(panel.getByRole('button', { name: 'Model: Small' })).toBeVisible();
  // The mode arrives both as a setting and as a mode; one control is enough.
  await expect(panel.getByRole('button', { name: /^Mode: / })).toHaveCount(1);
  await expect(panel.getByRole('button', { name: 'Send', exact: true })).toBeInViewport({
    ratio: 1,
  });
  const overflows = await panel.evaluate((element) =>
    [element, ...element.querySelectorAll('*')].some(
      (one) => one.scrollWidth > one.clientWidth + 1 && getComputedStyle(one).overflowX === 'auto',
    ),
  );
  expect(overflows).toBe(false);

  await panel.getByRole('button', { name: 'Chat options' }).click();
  await page.getByRole('menuitem', { name: /Reasoning effort/ }).click();
  await page.getByRole('menu').getByText('Low').click();
  await panel.getByRole('button', { name: 'Chat options' }).click();
  await expect(page.getByRole('menuitem', { name: /Reasoning effort: Low/ })).toBeVisible();
});

test('a row dragged from the tree is attached wherever it lands in the chat', async ({
  openApp,
  workspace,
  server,
}) => {
  await shop(workspace, server.url);
  const page = await openApp();
  await page.getByRole('treeitem', { name: /Shop/ }).click();
  const panel = await openChat(page);
  await say(panel, 'say Drop it here.');
  await expect(conversation(panel)).toContainText('Drop it here.');
  await page.getByRole('treeitem', { name: /Create order/ }).dragTo(conversation(panel));
  await expect(panel.getByRole('list', { name: 'Attached' })).toContainText('Create order');
});
