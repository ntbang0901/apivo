import { mkdir, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import { blankRequest } from '../../src/state/blank';
import { shop } from './agentSteps';
import { expect } from './app';
import { answerInChat, conversation, field, openChat, say, test } from './chatSteps';

test('the app own tools are asked about once, and anything else shows what would run', async ({
  openApp,
}) => {
  const page = await openApp();
  const panel = await openChat(page);
  await say(panel, 'permit find');
  // The agent's question about a tool of the app is answered by the app, which asks its own.
  await answerInChat(panel, 'Ask before changes');
  await expect(conversation(panel)).toContainText('permission: once.');
  await expect(panel.getByText('Waiting for your answer')).toBeHidden();

  // A title claiming to be a tool of the app changes nothing.
  await say(panel, 'ask rm -rf build\u202Egnp.sh');
  const question = panel.getByRole('region', {
    name: 'Codex asks to run a command on your computer',
  });
  await expect(question).toContainText('rm -rf build⟨U+202E⟩gnp.sh');
  await expect(question).toContainText("apivo doesn't control this");
  await expect(question.getByRole('button', { name: 'Reject' })).toBeFocused();
  await answerInChat(panel, 'Reject');
  await expect(conversation(panel)).toContainText('chose no.');
});

test('Stop ends a request the agent is sending', async ({ openApp, workspace, server }) => {
  const path = '/slow?ms=30000';
  const { parent } = await shop(workspace, server.url);
  const slow = blankRequest({ name: 'Slow order', method: 'POST', url: `${server.url}${path}` });
  const id = await workspace.add({ kind: 'request', ...slow }, { parent });
  const page = await openApp();
  const panel = await openChat(page);
  await say(panel, `call send_request {"id":"${id}"}`);
  await answerInChat(panel, 'Ask before changes');
  await answerInChat(panel, 'Allow');
  await expect.poll(() => server.open.has(path)).toBe(true);
  await field(panel).press('Escape');
  await expect.poll(() => server.open.has(path)).toBe(false);
  await expect(panel.getByText('Stopped', { exact: true })).toBeVisible();
  await say(panel, 'say Ready again.');
  await expect(conversation(panel)).toContainText('Ready again.');
});

test('Stop ends a collection the agent is running', async ({ openApp, workspace, server }) => {
  const path = '/slow?ms=30000&run';
  const { parent } = await shop(workspace, server.url);
  const slow = blankRequest({ name: 'Slow one', url: `${server.url}${path}` });
  await workspace.add({ kind: 'request', ...slow }, { parent });
  const page = await openApp();
  const panel = await openChat(page);
  await say(panel, `call run_tests {"items":["${parent}"]}`);
  await answerInChat(panel, 'Ask before changes');
  await answerInChat(panel, 'Allow');
  await expect.poll(() => server.open.has(path)).toBe(true);
  await panel.getByRole('button', { name: 'Stop', exact: true }).click();
  await expect.poll(() => server.open.has(path)).toBe(false);
  await expect(panel.getByText('Stopped', { exact: true })).toBeVisible();
});

test('an agent that will not stop can be forced, and started again', async ({ openApp }) => {
  const page = await openApp();
  const panel = await openChat(page);
  await say(panel, 'ignore-cancel', 'say Busy.', 'sleep 60000');
  await expect(conversation(panel)).toContainText('Busy.');
  await panel.getByRole('button', { name: 'Stop', exact: true }).click();
  await panel.getByRole('button', { name: 'Force quit' }).click({ timeout: 10_000 });
  await expect(conversation(panel)).toContainText('Codex was forced to quit.');
  await panel.getByRole('button', { name: 'Restart' }).click();
  await say(panel, 'say Back.');
  await expect(conversation(panel)).toContainText('Back.');
});

test('a crash or a broken protocol ends the turn with words, and the chat goes on', async ({
  openApp,
}) => {
  const page = await openApp();
  const panel = await openChat(page);
  await say(panel, 'raw not json at all', 'say Still here.', 'stderr last words', 'crash');
  await expect(conversation(panel)).toContainText('Still here.');
  await expect(conversation(panel)).toContainText('Codex closed unexpectedly.');
  await conversation(panel).getByText('Details').click();
  await expect(conversation(panel)).toContainText('fake agent: crashing as told');
  await panel.getByRole('button', { name: 'Restart' }).click();
  await say(panel, 'say After the restart.');
  await expect(conversation(panel)).toContainText('After the restart.');
  await say(panel, 'raw too-long');
  await expect(conversation(panel)).toContainText('a message too large to read');
});

test('an agent of another protocol version says so before anything is sent', async ({
  openApp,
  workspace,
  bridge,
}) => {
  const home = join(bridge.folder, 'data/agents/work', workspace.id);
  await mkdir(home, { recursive: true });
  await writeFile(join(home, 'fake-agent.json'), JSON.stringify({ protocol: 2 }));
  const page = await openApp();
  const panel = await openChat(page);
  await field(panel).fill('hello');
  await field(panel).press('Enter');
  await expect(panel).toContainText('speaks a protocol the app does not');
  await expect(field(panel)).toHaveValue('hello');
});

test('what an agent writes loads nothing and opens nothing by itself', async ({
  openApp,
  server,
}) => {
  const page = await openApp();
  const panel = await openChat(page);
  await say(
    panel,
    `say <img src="${server.url}/a"> ![b](${server.url}/b) <iframe src="${server.url}/c"></iframe>`,
    'say  [run](javascript:alert(1)) [docs](https://example.com/x)',
    `say \\n\\n<table background="${server.url}/d"><tr><td background="${server.url}/e">f</td></tr></table>`,
  );
  await expect(conversation(panel)).toContainText(`${server.url}/b`);
  await expect(conversation(panel).getByRole('link', { name: 'docs' })).toBeVisible();
  await expect(conversation(panel)).toContainText('https://example.com/x');
  await expect(conversation(panel).locator('img, iframe, [href^="javascript"]')).toHaveCount(0);
  await page.waitForTimeout(500);
  expect(server.received).toEqual([]);
});

test('turning agents off takes the chat away', async ({ openApp, bridge }) => {
  const page = await openApp();
  const panel = await openChat(page);
  await bridge.call('settings.change', {
    change: { agents: { enabled: false, keepDays: 90, quickActions: true } },
  });
  await expect(panel).toBeHidden();
  await page.keyboard.press('ControlOrMeta+Alt+KeyI');
  await expect(panel).toBeHidden();
});
