import type { Locator } from '@playwright/test';
import { shop } from './agentSteps';
import { expect } from './app';
import { answerInChat, conversation, field, openChat, say, test } from './chatSteps';

const caretAt = (input: Locator, position: number) =>
  input.evaluate(
    (element, at) => (element as HTMLTextAreaElement).setSelectionRange(at, at),
    position,
  );

test('the keyboard is in the message field again after every button that goes away', async ({
  openApp,
  workspace,
  server,
}) => {
  const { get } = await shop(workspace, server.url);
  const page = await openApp();
  await page.getByRole('treeitem', { name: /Shop/ }).click();
  await page.getByRole('treeitem', { name: /Get orders/ }).dblclick();
  const panel = await openChat(page);
  const input = field(panel);
  await expect(input).toBeFocused();
  await panel.getByRole('button', { name: 'Got it' }).click();
  await expect(input).toBeFocused();

  await say(panel, 'call find {"query":"orders"}', 'say Found them.');
  await answerInChat(panel, 'Ask before changes');
  await expect(input).toBeFocused();
  await expect(conversation(panel)).toContainText('Found them.');

  await say(panel, 'stream 400');
  await expect(conversation(panel)).toContainText('word-3 ');
  await input.fill('say One more.');
  await panel.getByRole('button', { name: 'Queue message' }).click();
  await panel.getByRole('button', { name: 'Do not send: say One more.' }).click();
  await expect(panel.getByRole('list', { name: 'Waiting to be sent' })).toBeHidden();
  await expect(input).toBeFocused();
  await panel.getByRole('button', { name: 'Stop', exact: true }).click();
  await expect(panel.getByText('Stopped', { exact: true })).toBeVisible();
  await expect(input).toBeFocused();
  await panel.getByRole('button', { name: 'Remove Get orders' }).click();
  await expect(input).toBeFocused();

  await say(panel, `rename ${get} List orders`);
  await expect(panel.getByRole('button', { name: 'Deny' })).toBeFocused();
  // While it waits for the user, it does not claim to be working.
  await expect(panel.getByText('Working…')).toBeHidden();
  await page.waitForTimeout(600);
  await page.keyboard.press('Enter');
  await expect(panel.getByText('Waiting for your answer')).toBeHidden();
  await expect(input).toBeFocused();

  await panel.getByRole('button', { name: 'New chat' }).click();
  await expect(panel.getByRole('heading', { name: 'New chat' })).toBeVisible();
  await expect(input).toBeFocused();
  await panel.getByRole('button', { name: 'History', exact: true }).click();
  await page.getByRole('dialog', { name: 'History' }).getByRole('button').first().click();
  await expect(conversation(panel)).toContainText('Found them.');
  await expect(input).toBeFocused();
});

test('what is attached with @ goes where the caret is, and writing goes on from there', async ({
  openApp,
  workspace,
  server,
}) => {
  await shop(workspace, server.url);
  const page = await openApp();
  const panel = await openChat(page);
  const input = field(panel);
  await input.fill('look at  and tell');
  await caretAt(input, 8);
  await panel.getByRole('button', { name: 'Attach' }).click();
  await expect(input).toHaveValue('look at @ and tell');
  await page.keyboard.type('Create');
  await expect(page.getByRole('option', { name: /Create order/ })).toBeVisible();
  await page.keyboard.press('Enter');
  await expect(panel.getByRole('list', { name: 'Attached' })).toContainText('Create order');
  await page.keyboard.type('it');
  await expect(input).toHaveValue('look at it and tell');
});

test('the name of the conversation is changed where it stands', async ({ openApp }) => {
  const page = await openApp();
  const panel = await openChat(page);
  await say(panel, 'say Hello.');
  await expect(conversation(panel)).toContainText('Hello.');
  await panel.getByRole('heading', { name: 'say Hello.' }).getByRole('button').click();
  await page.keyboard.type('Greetings');
  await page.keyboard.press('Enter');
  await expect(panel.getByRole('heading', { name: 'Greetings' })).toBeVisible();
});

test('Restart is offered only while the agent is gone', async ({ openApp }) => {
  const page = await openApp();
  const panel = await openChat(page);
  await say(panel, 'stderr boom', 'crash');
  const restart = panel.getByRole('button', { name: 'Restart' });
  await restart.click();
  await expect(restart).toBeHidden();
  await expect(field(panel)).toBeFocused();
  await say(panel, 'say Back again.');
  await expect(conversation(panel)).toContainText('Back again.');
});
