import { join } from 'node:path';
import type { Browser, Page } from '@playwright/test';
import type { Api, Doc } from '../../src/engine/api';
import { test as base, expect, openSection } from './app';
import { type Bridge, startBridge } from './bridge';
import { type SyncServer, startSyncServer } from './syncServer';

/** One person at their own machine. */
interface Person {
  page: Page;
  bridge: Bridge;
  call<M extends keyof Api>(method: M, params?: Api[M]['params']): Promise<Api[M]['result']>;
}

const test = base.extend<{ team: SyncServer; newcomers: (name: string) => Promise<Person> }>({
  // biome-ignore lint/correctness/noEmptyPattern: Playwright requires the first parameter to be an object
  team: async ({}, use) => {
    const server = await startSyncServer();
    await use(server);
    await server.remove();
  },
  newcomers: async ({ browser }, use) => {
    const made: (() => Promise<void>)[] = [];
    await use((name) => newcomer(browser, name, made));
    for (const close of made) await close();
  },
});

/** A fresh machine with a workspace of its own open, as the app is after installing. */
async function newcomer(
  browser: Browser,
  name: string,
  made: (() => Promise<void>)[],
): Promise<Person> {
  const bridge = await startBridge();
  const context = await browser.newContext({
    locale: 'en-US',
    viewport: { width: 1280, height: 800 },
  });
  made.push(async () => {
    await context.close();
    await bridge.stop();
  });
  const path = join(bridge.folder, 'own');
  await bridge.call('workspace.create', { path, name });
  await bridge.call('state.set', { key: 'lastWorkspace', value: path, app: true });
  const page = await context.newPage();
  await page.goto(bridge.url);
  await page.getByRole('contentinfo').waitFor();
  return person(bridge, page, path);
}

async function person(bridge: Bridge, page: Page, path: string): Promise<Person> {
  const { id } = await bridge.call('workspace.open', { path });
  return { page, bridge, call: (method, params) => bridge.call(method, params, id) };
}

const status = (page: Page) => page.getByRole('contentinfo');
const panel = (page: Page) => page.getByRole('region', { name: 'Sync' });
const tree = (page: Page, name: RegExp) => page.getByRole('treeitem', { name }).first();

async function openPanel(page: Page) {
  if (await panel(page).isVisible()) return;
  await page.getByRole('button', { name: 'Sync', exact: true }).first().click();
  await expect(panel(page)).toBeVisible();
}

async function openRequest(page: Page, name: RegExp) {
  const items = page.getByRole('button', { name: 'Items', exact: true });
  if ((await items.getAttribute('aria-pressed')) !== 'true') await items.click();
  await openSection(page, 'Collections');
  if (!(await tree(page, name).isVisible())) await tree(page, /Shop API/).click();
  await tree(page, name).dblclick();
}

const address = (page: Page) =>
  page.getByRole('combobox', { name: 'URL' }).filter({ visible: true });

async function retype(page: Page, url: string) {
  await address(page).fill(url);
  await page.keyboard.press('ControlOrMeta+s');
}

const chosen = (name: string) => `${name} keeps a long passphrase`;

/** Adds an account on the server and returns the one-time code from the message to send. */
function invited(team: SyncServer, login: string, name: string): string {
  const message = team.member('add', login, '--name', name);
  expect(message).toContain(team.invite);
  const code = /s1p_\S+/.exec(message)?.[0];
  if (!code) throw new Error(`no one-time code in: ${message}`);
  return code;
}

/** Everything a new teammate does in the window, from the invite link to the team's workspace. */
async function join_(who: Person, team: SyncServer, login: string, code: string) {
  const { page } = who;
  await openPanel(page);
  await panel(page).getByRole('button', { name: 'Sync with a server…' }).click();
  await page.getByRole('textbox', { name: 'Invite link or server URL' }).fill(team.invite);
  await page.getByRole('button', { name: 'Next', exact: true }).click();
  await page.getByRole('textbox', { name: 'Username' }).fill(login);
  await page.getByLabel('Password').fill(code);
  await page.getByRole('button', { name: 'Sign in', exact: true }).click();
  const choose = page.getByRole('dialog', { name: 'Choose your password' });
  await choose.getByLabel('New password', { exact: true }).fill(chosen(login));
  await choose.getByLabel('New password again').fill(chosen(login));
  await choose.getByRole('button', { name: 'Sign in' }).click();
  const step = page.getByRole('dialog', { name: 'Choose a workspace' });
  await expect(step.getByRole('radio', { name: 'Download' })).toBeChecked();
  await step.getByRole('combobox', { name: 'Workspace on server' }).click();
  await page.getByRole('option', { name: /Cửa hàng sách/ }).click();
  const path = join(who.bridge.folder, 'team');
  await step.getByRole('textbox', { name: 'New folder on this machine' }).fill(path);
  await step.getByRole('button', { name: 'Download' }).click();
  await expect(step).toBeHidden();
  await expect(status(page)).toContainText('Synced');
  return person(who.bridge, page, path);
}

test('three people share a server, and one who is turned off stops at once', async ({
  bridge,
  page,
  workspace,
  team,
  newcomers,
}) => {
  test.setTimeout(150_000);
  await bridge.call('state.set', { key: 'lastWorkspace', value: workspace.path, app: true });
  const owner = await person(bridge, page, workspace.path);
  await page.goto(bridge.url);
  await page.getByRole('contentinfo').waitFor();
  const made = await owner.call('item.create', {
    doc: { kind: 'collection', name: 'Shop API' } as Doc,
    place: {},
  });
  for (const [name, url] of [
    ['List books', 'https://api.test/books'],
    ['Create order', 'https://api.test/orders'],
    ['Cancel order', 'https://api.test/cancel'],
  ]) {
    await owner.call('item.create', {
      doc: { kind: 'request', name, method: 'GET', url } as Doc,
      place: { parent: made.id },
    });
  }

  // The owner uploads it for the whole team, which is what the app offers first.
  await openPanel(page);
  await panel(page).getByRole('button', { name: 'Sync with a server…' }).click();
  await page.getByRole('textbox', { name: 'Invite link or server URL' }).fill(team.invite);
  await page.getByRole('button', { name: 'Next', exact: true }).click();
  await page.getByRole('textbox', { name: 'Username' }).fill(team.login);
  await page.getByLabel('Password').fill(team.password);
  await page.getByRole('button', { name: 'Sign in', exact: true }).click();
  const upload = page.getByRole('dialog', { name: 'Choose a workspace' });
  await expect(upload.getByRole('combobox', { name: 'Who can open it' })).toHaveText(
    /Team can edit/,
  );
  await upload.getByRole('button', { name: 'Upload' }).click();
  await expect(status(page)).toContainText('Synced');

  const linh = await join_(
    await newcomers('Linh'),
    team,
    'linh',
    invited(team, 'linh', 'Linh Tran'),
  );
  const minh = await join_(await newcomers('Minh'), team, 'minh', invited(team, 'minh', 'Minh Le'));
  expect(team.member('list')).toContain('linh');

  // Each of the three edits a request, and the other two receive it without pressing anything.
  await openRequest(linh.page, /List books/);
  await openRequest(minh.page, /List books/);
  await openRequest(page, /List books/);
  await retype(linh.page, 'https://api.test/books?by=linh');
  await expect(address(page)).toHaveValue('https://api.test/books?by=linh', { timeout: 20_000 });
  await expect(address(minh.page)).toHaveValue('https://api.test/books?by=linh', {
    timeout: 20_000,
  });
  await openPanel(minh.page);
  await expect(panel(minh.page)).toContainText('Who can open it: Team can edit');

  await openRequest(minh.page, /Create order/);
  await retype(minh.page, 'https://api.test/orders?by=minh');
  await openRequest(page, /Create order/);
  await expect(address(page)).toHaveValue('https://api.test/orders?by=minh', { timeout: 20_000 });

  team.member('off', 'linh');
  await openRequest(linh.page, /Cancel order/);
  await retype(linh.page, 'https://api.test/cancel?by=linh');
  await expect(status(linh.page)).toContainText('Signed out', { timeout: 40_000 });
  await openPanel(linh.page);
  await expect(panel(linh.page)).toContainText("You've been signed out of this server");

  // The other two carry on, and nothing of theirs or new reaches the one turned off.
  await openRequest(page, /List books/);
  await retype(page, 'https://api.test/books?by=owner');
  await openRequest(minh.page, /List books/);
  await expect(address(minh.page)).toHaveValue('https://api.test/books?by=owner', {
    timeout: 20_000,
  });
  await openRequest(page, /Cancel order/);
  await expect(address(page)).toHaveValue('https://api.test/cancel');
  await openRequest(linh.page, /List books/);
  await expect(address(linh.page)).toHaveValue('https://api.test/books?by=linh');
});
