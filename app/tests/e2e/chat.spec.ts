import { join } from 'node:path';
import type { Locator, Page } from '@playwright/test';
import { a11yProblems } from './a11yRules';
import { answer, shop } from './agentSteps';
import { test as base, expect } from './app';
import { startBridge } from './bridge';

const test = base.extend({
  // Every agent is the fake one, so the test needs none installed and finds none of the user's.
  bridge: async ({ language }, use) => {
    const agent = join(import.meta.dirname, 'fakeAgent.mjs');
    const bridge = await startBridge(undefined, { language, flags: ['--agent', agent] });
    await use(bridge);
    await bridge.stop();
  },
});

async function openChat(page: Page): Promise<Locator> {
  await page.keyboard.press('ControlOrMeta+Alt+KeyI');
  const panel = page.getByRole('complementary', { name: 'AI chat' });
  await expect(panel.getByRole('button', { name: 'Agent: Codex' })).toBeVisible();
  return panel;
}

const field = (panel: Locator) => panel.getByRole('textbox', { name: /^Message to/ });

/** One step per line, which the fake agent follows. */
async function say(panel: Locator, ...steps: string[]): Promise<void> {
  await field(panel).fill(steps.join('\n'));
  await field(panel).press('Enter');
}

const conversation = (panel: Locator) => panel.getByRole('region', { name: 'Conversation' });

/** Answers a question of the app in the conversation. One ignores answers given as it comes up. */
async function answerInChat(panel: Locator, name: string): Promise<void> {
  const button = panel.getByRole('button', { name, exact: true });
  await expect(button).toBeVisible();
  await panel.page().waitForTimeout(600);
  await button.click();
}

test('a conversation opens with no tab, streams, and stays while tabs change', async ({
  openApp,
  workspace,
  server,
}) => {
  await shop(workspace, server.url);
  const page = await openApp();
  const panel = await openChat(page);
  await say(panel, 'say Hello from the agent.', 'plan Read; Write', 'stream 40');
  await expect(conversation(panel)).toContainText('Hello from the agent.');
  await expect(conversation(panel)).toContainText('word-40');
  await expect(conversation(panel)).toContainText('Tasks 0/2');
  await expect(panel.getByRole('heading', { name: /say Hello from the agent/ })).toBeVisible();
  await field(panel).fill('half written');

  await page.getByRole('treeitem', { name: /Shop/ }).click();
  for (const name of [/Get orders/, /Create order/]) {
    await page.getByRole('treeitem', { name }).dblclick();
  }
  // The request looked at is attached, and can be taken off.
  await expect(panel.getByRole('list', { name: 'Attached' })).toContainText('Create order');
  await page.getByRole('tab', { name: /Get orders/ }).click();
  await expect(panel.getByRole('list', { name: 'Attached' })).toContainText('Get orders');
  await panel.getByRole('button', { name: 'Remove Get orders' }).click();
  await expect(panel.getByRole('list', { name: 'Attached' })).toBeHidden();
  await expect(field(panel)).toHaveValue('half written');
  await expect(conversation(panel)).toContainText('word-40');
  const inPanel = (await a11yProblems(page)).filter((one) => !one.includes('"Tabs"'));
  expect(inPanel).toEqual([]);

  // Closing the panel loses nothing either.
  await page.keyboard.press('ControlOrMeta+Alt+KeyI');
  await expect(panel).toBeHidden();
  await page.keyboard.press('ControlOrMeta+Alt+KeyI');
  await expect(field(panel)).toHaveValue('half written');
});

test('an edit is asked for in the conversation, shows in the tab, and the turn is undone', async ({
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

  await expect(panel.getByText('Waiting for your answer')).toBeVisible();
  await expect(page.getByRole('dialog')).toBeHidden();
  await answerInChat(panel, 'Ask before changes');
  // The change itself, with what is there now and what would be.
  await expect(panel.getByRole('region', { name: /List orders|change/i })).toContainText('List orders');
  expect((await workspace.call('item.read', { id: get })).doc.name).toBe('Get orders');
  await answerInChat(panel, 'Allow');

  await expect(page.getByRole('tab', { name: /List orders/ })).toBeVisible();
  await expect(panel.getByText('Changed 1 item')).toBeVisible();
  await panel.getByRole('button', { name: 'Undo turn' }).click();
  await expect(page.getByRole('tab', { name: /Get orders/ })).toBeVisible();
  await expect(panel.getByText('Undone')).toBeVisible();
});

test('a closed panel asks in a dialog, and Stop dismisses a question in the chat', async ({
  openApp,
  workspace,
  server,
}) => {
  const { get } = await shop(workspace, server.url);
  const page = await openApp();
  const panel = await openChat(page);
  await say(panel, `rename ${get} List orders`);
  await answerInChat(panel, 'Ask before changes');
  await expect(panel.getByRole('button', { name: 'Allow', exact: true })).toBeVisible();

  await page.keyboard.press('ControlOrMeta+Alt+KeyI');
  await expect(page.getByRole('dialog')).toContainText('List orders');
  await answer(page, 'Deny');
  await expect(page.getByRole('dialog')).toBeHidden();
  await page.keyboard.press('ControlOrMeta+Alt+KeyI');
  await expect(field(panel)).toBeVisible();

  await say(panel, `rename ${get} List orders`, 'say Done anyway.');
  await expect(panel.getByRole('button', { name: 'Allow', exact: true })).toBeVisible();
  await panel.getByRole('button', { name: 'Stop', exact: true }).click();
  await expect(panel.getByText('Waiting for your answer')).toBeHidden();
  await expect(panel.getByText('Stopped', { exact: true })).toBeVisible();
  await expect(page.getByRole('dialog')).toBeHidden();
  await say(panel, 'say Still here.');
  await expect(conversation(panel)).toContainText('Still here.');
  expect((await workspace.call('item.read', { id: get })).doc.name).toBe('Get orders');
});
