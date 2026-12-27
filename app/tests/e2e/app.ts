import { join } from 'node:path';
import { test as base, type Page } from '@playwright/test';
import type { Api, Doc, Language, Spot } from '../../src/engine/api';
import { type Bridge, startBridge } from './bridge';
import { startServer, type TestServer } from './server';

/** Một workspace thật trên đĩa, dựng qua đúng các lời gọi mà giao diện dùng. */
export interface TestWorkspace {
  id: string;
  path: string;
  add(doc: Doc, place?: Spot): Promise<string>;
  call<M extends keyof Api>(method: M, params?: Api[M]['params']): Promise<Api[M]['result']>;
}

interface Fixtures {
  /** Máy chưa từng mở app, nên có phần giới thiệu. */
  firstRun: boolean;
  /** Rỗng là để nguyên mặc định của app. */
  language: Language | '';
  bridge: Bridge;
  server: TestServer;
  workspace: TestWorkspace;
  /** App đã mở sẵn `workspace`. Dựng dữ liệu trước rồi mới gọi. */
  openApp: () => Promise<Page>;
}

export const test = base.extend<Fixtures>({
  firstRun: [false, { option: true }],
  language: ['vi', { option: true }],
  bridge: async ({ firstRun, language }, use) => {
    const bridge = await startBridge(undefined, { firstRun, language });
    await use(bridge);
    await bridge.stop();
  },
  // biome-ignore lint/correctness/noEmptyPattern: như trên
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
      // Mã vào cửa nằm sau dấu thăng, nên đi thẳng tới đó lần nữa thì trang không tải lại.
      await page.goto('about:blank');
      await page.goto(bridge.url);
      await page.getByRole('contentinfo').waitFor();
      return page;
    });
  },
});

export { expect } from '@playwright/test';

/** Mở một mục gập trong thanh bên. Đang mở rồi thì để yên. */
export async function openSection(page: Page, name: string): Promise<void> {
  const head = page.getByTestId('sidebar').getByRole('button', { name, exact: true }).first();
  if ((await head.getAttribute('aria-expanded')) !== 'true') await head.click();
}

/** Mở một việc trong menu Công cụ ở thanh dưới. */
export async function openTool(page: Page, name: string): Promise<void> {
  await page.getByRole('button', { name: 'Công cụ', exact: true }).click();
  await page.getByRole('menuitem', { name: new RegExp(`^${name}`) }).click();
}
