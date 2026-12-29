import type { Page } from '@playwright/test';
import { blankCollection, blankRequest } from '../../src/state/blank';
import type { Agent, Reply } from './agentClient';
import { expect, type TestWorkspace } from './app';

export async function shop(workspace: TestWorkspace, url: string) {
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

export const dialog = (page: Page, name: RegExp) => page.getByRole('dialog', { name });
/** A question ignores answers given right as it comes up. */
export async function readQuestion(page: Page) {
  await page.getByRole('dialog').waitFor();
  await page.waitForTimeout(600);
}

export async function answer(page: Page, name: string) {
  await readQuestion(page);
  await page.getByRole('dialog').getByRole('button', { name, exact: true }).click();
}

export async function connect(page: Page, agent: Agent) {
  const found = agent.call('find');
  await dialog(page, /Let Test agent work/).waitFor();
  await answer(page, 'Ask before changes');
  expect((await found).isError).toBe(false);
}

export async function revision(agent: Agent, id: string): Promise<string> {
  const read = await agent.call('read', { ids: [id] });
  return (read.data.items as { revision: string }[])[0]?.revision ?? '';
}

export const rename = (id: string, at: string, name: string) => ({
  changes: [{ id, revision: at, patch: [{ op: 'add', path: '/name', value: name }] }],
});

/** What a call ended with, also when the user took long enough for the agent to be told to come back. */
export async function outcome(agent: Agent, call: Promise<Reply>): Promise<Reply> {
  const early = await call;
  if (early.data.status !== 'waiting_for_user') return early;
  return await agent.call('read_result', { id: early.data.id });
}
