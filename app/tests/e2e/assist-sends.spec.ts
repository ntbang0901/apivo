import { blankRequest } from '../../src/state/blank';
import { expect } from './app';
import { address, agentSays, call, chat, count, fromMenu, sent, shop } from './assistSteps';
import { answerInChat, conversation, test } from './chatSteps';

test('a POST is asked about before it is sent, and denying it sends nothing', async ({
  openApp,
  workspace,
  server,
  bridge,
}) => {
  const { parent } = await shop(workspace, server.url, '/books');
  const post = await workspace.add(
    {
      kind: 'request',
      ...blankRequest({ name: 'Add book', method: 'POST', url: `${server.url}/books` }),
    },
    { parent },
  );
  await agentSays(bridge, workspace, {
    to: 'Debug the request',
    steps: [call('send_request', { id: post }), 'say Looked.'],
  });
  const page = await openApp();
  await sent(page, /200 OK/);
  await page.getByRole('treeitem', { name: /Add book/ }).click();
  const before = server.received.length;
  const panel = await fromMenu(page, 'Debug request');
  await answerInChat(panel, 'Ask before changes');
  await expect(panel.getByRole('region', { name: /wants to/ })).toContainText('POST');
  expect(server.received.length).toBe(before);
  await answerInChat(panel, 'Deny');
  await expect(conversation(panel)).toContainText('Looked.');
  expect(server.received.length).toBe(before);
});

test('with no response yet, visualizing sends exactly once and draws it', async ({
  openApp,
  workspace,
  server,
  bridge,
}) => {
  const { get } = await shop(workspace, server.url, '/books');
  const drawn = "pm.visualizer.set('<h1>Books {{total}}</h1>', pm.response.json());";
  await agentSays(bridge, workspace, {
    to: 'Visualize the response',
    steps: [
      call('send_request', { id: get }),
      call('send_request', { id: get }),
      `script ${get} ${drawn}`,
      'say Drawn.',
    ],
  });
  const page = await openApp();
  await page.getByRole('treeitem', { name: /Shop/ }).click();
  await page.getByRole('treeitem', { name: /Get total/ }).click();
  const panel = await fromMenu(page, 'Visualize response');
  await answerInChat(panel, 'Ask before changes');
  // The address was never sent to by the user, so the send is asked about.
  await answerInChat(panel, 'Allow');
  await answerInChat(panel, 'Allow');
  await expect(conversation(panel)).toContainText('Drawn.');
  expect(count(server.received, '/books')).toBe(1);
  await expect(
    page.frameLocator('iframe').getByRole('heading', { name: 'Books 24' }),
  ).toBeVisible();
});

test('unsaved text is saved first, or nothing is asked', async ({
  openApp,
  workspace,
  server,
  bridge,
}) => {
  const { get } = await shop(workspace, server.url, '/books');
  await agentSays(bridge, workspace, { to: 'Debug the request', steps: ['say Looked.'] });
  const page = await openApp();
  await sent(page, /200 OK/);
  await address(page).fill(`${server.url}/echo`);
  await page.keyboard.press('Escape');
  const panel = await fromMenu(page, 'Debug request');
  const asked = page.getByRole('dialog', { name: '“Get total” has unsaved changes' });
  await expect(asked).toContainText('The agent reads the saved request.');
  await asked.getByRole('button', { name: 'Cancel' }).click();
  await expect(asked).toBeHidden();
  await expect(panel).toBeHidden();
  expect((await workspace.call('item.read', { id: get })).doc).toMatchObject({
    url: `${server.url}/books`,
  });

  await fromMenu(page, 'Debug request');
  await asked.getByRole('button', { name: 'Save and continue' }).click();
  await expect(conversation(chat(page))).toContainText('Looked.');
  expect((await workspace.call('item.read', { id: get })).doc).toMatchObject({
    url: `${server.url}/echo`,
  });
});
