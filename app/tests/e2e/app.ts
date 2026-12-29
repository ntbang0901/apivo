import { join } from 'node:path';
import { test as base, type Page } from '@playwright/test';
import type { Api, Doc, Language, Spot } from '../../src/engine/api';
import { type Bridge, startBridge } from './bridge';
import { startServer, type TestServer } from './server';

/** A real workspace on disk, built through the very calls the interface uses. */
export interface TestWorkspace {
  id: string;
  path: string;
  add(doc: Doc, place?: Spot): Promise<string>;
  call<M extends keyof Api>(method: M, params?: Api[M]['params']): Promise<Api[M]['result']>;
}

interface Fixtures {
  /** A machine that never opened the app, so it has the introduction. */
  firstRun: boolean;
  /** Empty leaves the app's defaults. */
  language: Language | '';
  bridge: Bridge;
  server: TestServer;
  workspace: TestWorkspace;
  /** The app is open on `workspace`. Build the data before calling. */
  openApp: () => Promise<Page>;
}

export const test = base.extend<Fixtures>({
  firstRun: [false, { option: true }],
  language: ['en', { option: true }],
  bridge: async ({ firstRun, language }, use) => {
    const bridge = await startBridge(undefined, { firstRun, language });
    await use(bridge);
    await bridge.stop();
  },
  // biome-ignore lint/correctness/noEmptyPattern: as above
  server: async ({}, use) => {
    const server = await startServer();
    await use(server);
    await server.stop();
  },
  workspace: async ({ bridge }, use) => {
    const path = join(bridge.folder, 'cua-hang-sach');
    const { id } = await bridge.call('workspace.create', { path, name: 'Cửa hàng sách' });
    await bridge.call('state.set', { key: 'lastWorkspace', value: path, app: true });
    await use({
      id,
      path,
      add: async (doc, place = {}) => (await bridge.call('item.create', { doc, place }, id)).id,
      call: (method, params) => bridge.call(method, params, id),
    });
  },
  openApp: async ({ bridge, page, workspace: _ }, use) => {
    await use(async () => {
      // The access token is after the hash, so going there again does not reload the page.
      await page.goto('about:blank');
      await page.goto(bridge.url);
      await page.getByRole('contentinfo').waitFor();
      return page;
    });
  },
});

export { expect } from '@playwright/test';

/** Opens a collapsible sidebar section. Already open, leave it. */
export async function openSection(page: Page, name: string): Promise<void> {
  const head = page.getByTestId('sidebar').getByRole('button', { name, exact: true }).first();
  if ((await head.getAttribute('aria-expanded')) !== 'true') await head.click();
}

/** Opens an entry of the status bar's Tools menu. */
export async function openTool(page: Page, name: string): Promise<void> {
  await page.getByRole('button', { name: 'Tools', exact: true }).click();
  await page.getByRole('menuitem', { name: new RegExp(`^${name}`) }).click();
}
