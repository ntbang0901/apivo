import { mkdir, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import type { Locator, Page } from '@playwright/test';
import { blankCollection, blankRequest } from '../../src/state/blank';
import { expect, type TestWorkspace } from './app';
import type { Bridge } from './bridge';

export const chat = (page: Page) => page.getByRole('complementary', { name: 'AI chat' });
export const address = (page: Page) =>
  page.getByRole('combobox', { name: 'URL' }).filter({ visible: true });

/** How agents of this workspace start from now on. */
export async function agentOptions(bridge: Bridge, workspace: TestWorkspace, options: object) {
  const home = join(bridge.folder, 'data/agents/work', workspace.id);
  await mkdir(home, { recursive: true });
  await writeFile(join(home, 'fake-agent.json'), JSON.stringify(options));
}

export interface Reply {
  to: string;
  steps: string[];
}

/** Answers the fake agent gives to what an app button wrote. */
export const agentSays = (bridge: Bridge, workspace: TestWorkspace, ...replies: Reply[]) =>
  agentOptions(bridge, workspace, { replies });

export const call = (tool: string, args: unknown) => `call ${tool} ${JSON.stringify(args)}`;

export async function shop(workspace: TestWorkspace, url: string, path = '/needs-header') {
  const parent = await workspace.add({ kind: 'collection', ...blankCollection('Shop') });
  const get = await workspace.add(
    { kind: 'request', ...blankRequest({ name: 'Get total', url: `${url}${path}` }) },
    { parent },
  );
  return { parent, get };
}

/** Opens the request and sends it, so there is a response and the address is one the user sends to. */
export async function sent(page: Page, status: RegExp): Promise<void> {
  await page.getByRole('treeitem', { name: /Shop/ }).click();
  await page.getByRole('treeitem', { name: /Get total/ }).click();
  await send(page);
  await expect(page.getByText(status).first()).toBeVisible();
}

export async function fromMenu(page: Page, name: string): Promise<Locator> {
  await page.getByRole('button', { name: 'Other ways to send' }).click();
  await page.getByRole('menuitem', { name }).click();
  return chat(page);
}

export const send = (page: Page) =>
  page.getByTestId('editor').getByRole('button', { name: 'Send', exact: true }).click();

export const count = (received: { path: string }[], path: string) =>
  received.filter((one) => one.path === path).length;
