import { mkdir, mkdtemp, readdir, readFile, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import type { Api, Doc, Spot } from '../../src/engine/api';
import { test as base, expect, openSection } from './app';
import { type Bridge, startBridge } from './bridge';
import { answerInChat, conversation, fakeAgentBridge } from './chatSteps';
import { type SyncServer, startSyncServer } from './syncServer';

/** One machine: its own engine, workspace and window. */
interface Machine {
  page: Page;
  bridge: Bridge;
  id: string;
  path: string;
  call<M extends keyof Api>(method: M, params?: Api[M]['params']): Promise<Api[M]['result']>;
  add(doc: Doc, place?: Spot): Promise<string>;
}

async function machine(bridge: Bridge, page: Page, path: string): Promise<Machine> {
  const { id } = await bridge.call('workspace.open', { path });
  await bridge.call('state.set', { key: 'lastWorkspace', value: path, app: true });
  await page.goto('about:blank');
  await page.goto(bridge.url);
  await page.getByRole('contentinfo').waitFor();
  const call: Machine['call'] = (method, params) => bridge.call(method, params, id);
  return {
    page,
    bridge,
    id,
    path,
    call,
    add: async (doc, place = {}) => (await call('item.create', { doc, place })).id,
  };
}

const test = base.extend<{ sync: SyncServer }>({
  // biome-ignore lint/correctness/noEmptyPattern: Playwright requires the first parameter to be an object
  sync: async ({}, use) => {
    const server = await startSyncServer();
    await use(server);
    await server.remove();
  },
});

async function signIn(who: Machine, sync: SyncServer): Promise<string> {
  const peeked = await who.call('remote.peek', { text: sync.invite });
  const { server, address, pin } = peeked;
  const { login, password } = sync;
  return (await who.call('remote.signIn', { server, address, pin, login, password, stay: true }))
    .id;
}

const status = (page: Page) => page.getByRole('contentinfo');
const tree = (page: Page, name: string | RegExp) => page.getByRole('treeitem', { name }).first();
const panel = (page: Page) => page.getByRole('region', { name: 'Sync' });
const questionDialog = (page: Page) => page.getByRole('dialog', { name: /Resolve conflict in/ });

async function openPanel(page: Page) {
  await page.getByRole('button', { name: 'Sync', exact: true }).first().click();
  await expect(panel(page)).toBeVisible();
}

/** The Sync pane is a sidebar tab, so to see the tree go back to the Items tab first. */
async function showCollections(page: Page) {
  const items = page.getByRole('button', { name: 'Items', exact: true });
  // Pressing the selected tab again closes the sidebar.
  if ((await items.getAttribute('aria-pressed')) !== 'true') await items.click();
  await openSection(page, 'Collections');
}

const request = (name: string, url: string): Doc =>
  ({ kind: 'request', name, method: 'GET', url }) as Doc;

/** A collection "Cửa hàng 📚" with two requests. */
async function shop(who: Machine) {
  const collection = await who.add({ kind: 'collection', name: 'Cửa hàng 📚' } as Doc);
  const first = await who.add(request('Danh sách sách', 'https://a.test/sach'), {
    parent: collection,
  });
  await who.add(request('Tạo đơn hàng', 'https://a.test/don'), { parent: collection });
  return { collection, first };
}

const read = async (who: Machine, id: string) => (await who.call('item.read', { id })).doc;

async function change(who: Machine, id: string, part: Partial<Record<string, unknown>>) {
  const { doc } = await who.call('item.read', { id });
  await who.call('item.save', { id, doc: { ...doc, ...part } as Doc });
}

const url = async (who: Machine, id: string) => ((await read(who, id)) as { url: string }).url;

/** Machine one uploaded the workspace, machine two downloaded it. */
async function pair(
  { bridge, page, workspace }: { bridge: Bridge; page: Page; workspace: { path: string } },
  sync: SyncServer,
  second: { bridge: Bridge; page: Page },
) {
  const an = await machine(bridge, page, workspace.path);
  const server = await signIn(an, sync);
  const made = await shop(an);
  await an.call('sync.connect', { server });
  const spaces = await an.call('remote.workspaces', { server });
  const shared = spaces.find(({ name }) => name === 'Cửa hàng sách')?.id ?? '';
  const spare = join(second.bridge.folder, 'nhap');
  await second.bridge.call('workspace.create', { path: spare, name: 'Nháp' });
  const path = join(second.bridge.folder, 'tai-ve');
  const draft = await second.bridge.call('workspace.open', { path: spare });
  const other = await second.bridge.call('remote.peek', { text: sync.invite });
  const signed = await second.bridge.call('remote.signIn', {
    server: other.server,
    address: other.address,
    pin: other.pin,
    login: sync.login,
    password: sync.password,
    stay: true,
  });
  await second.bridge.call(
    'sync.checkout',
    { server: signed.id, workspace: shared, path },
    draft.id,
  );
  const binh = await machine(second.bridge, second.page, path);
  return { an, binh, ...made };
}

const second = test.extend<{ second: { bridge: Bridge; page: Page } }>({
  second: async ({ browser }, use) => {
    const bridge = await startBridge();
    const context = await browser.newContext({
      locale: 'en-US',
      viewport: { width: 1280, height: 800 },
    });
    await use({ bridge, page: await context.newPage() });
    await context.close();
    await bridge.stop();
  },
});

second(
  'dán link mời, đưa workspace lên, máy kia tải về và thấy ngay chỗ vừa sửa',
  async ({ bridge, page, workspace, sync, second }) => {
    const an = await machine(bridge, page, workspace.path);
    const { first } = await shop(an);
    await openPanel(page);
    await panel(page).getByRole('button', { name: 'Sync with a server…' }).click();
    const connect = page.getByRole('dialog', { name: 'Sync with a server' });
    await connect.getByRole('textbox', { name: 'Invite link or server URL' }).fill(sync.invite);
    await connect.getByRole('button', { name: 'Next', exact: true }).click();
    const login = page.getByRole('dialog', { name: 'Sign in to the server' });
    await login.getByRole('textbox', { name: 'Username' }).fill('an');
    await login.getByLabel('Password').fill('sai-roi-nhe-ban');
    await login.getByRole('button', { name: 'Sign in' }).click();
    await expect(login.getByRole('alert')).toBeVisible();
    await expect(login.getByRole('textbox', { name: 'Username' })).toHaveValue('an');
    await login.getByLabel('Password').fill(sync.password);
    await login.getByRole('button', { name: 'Sign in' }).click();
    const choose = page.getByRole('dialog', { name: 'Choose a workspace' });
    await expect(choose.getByText('uploads 3 items')).toBeVisible();
    await choose.getByRole('button', { name: 'Upload' }).click();
    await expect(status(page)).toContainText('Synced');
    await expect(panel(page).getByRole('status').first()).toContainText('Synced');

    const spare = join(second.bridge.folder, 'nhap');
    await second.bridge.call('workspace.create', { path: spare, name: 'Nháp' });
    await second.bridge.call('state.set', { key: 'lastWorkspace', value: spare, app: true });
    await second.page.goto(second.bridge.url);
    await second.page.getByRole('contentinfo').waitFor();
    await openPanel(second.page);
    await panel(second.page).getByRole('button', { name: 'Sync with a server…' }).click();
    await second.page.getByRole('textbox', { name: 'Invite link or server URL' }).fill(sync.invite);
    await second.page.getByRole('button', { name: 'Next', exact: true }).click();
    await second.page.getByRole('textbox', { name: 'Username' }).fill('an');
    await second.page.getByLabel('Password').fill(sync.password);
    await second.page.getByRole('button', { name: 'Sign in', exact: true }).click();
    const download = second.page.getByRole('dialog', { name: 'Choose a workspace' });
    await download.getByRole('radio', { name: 'Download' }).click();
    await download.getByRole('combobox', { name: 'Workspace on server' }).click();
    await second.page.getByRole('option', { name: /Cửa hàng sách/ }).click();
    const path = join(second.bridge.folder, 'tai-ve');
    await download.getByRole('textbox', { name: 'New folder on this machine' }).fill(path);
    await download.getByRole('button', { name: 'Download' }).click();
    await expect(download).toBeHidden();
    await showCollections(second.page);
    await tree(second.page, /Cửa hàng 📚/).click();
    await tree(second.page, /Danh sách sách/).dblclick();
    const address = second.page.getByRole('combobox', { name: 'URL' });
    await expect(address).toHaveValue('https://a.test/sach');

    await showCollections(page);
    await tree(page, /Cửa hàng 📚/).click();
    await tree(page, /Danh sách sách/).dblclick();
    await page.getByRole('combobox', { name: 'URL' }).fill('https://a.test/sach-moi');
    await page.keyboard.press('ControlOrMeta+s');
    // Nobody presses anything on the other machine.
    await expect(address).toHaveValue('https://a.test/sach-moi', { timeout: 20_000 });
    expect(await url(an, first)).toBe('https://a.test/sach-moi');
  },
);

second(
  'sửa hai header khác nhau lúc mất mạng thì có mạng lại là đủ cả hai',
  async ({ bridge, page, workspace, sync, second }) => {
    const { an, binh, first } = await pair({ bridge, page, workspace }, sync, second);
    await sync.stop();
    await change(an, first, { headers: [{ name: 'X-An', value: '1' }] });
    await change(binh, first, { description: 'ghi chú của máy hai' });
    await expect(status(page)).toContainText('1 unsent change', {
      timeout: 20_000,
    });
    await sync.start();
    await an.call('sync.now');
    await binh.call('sync.now');
    await an.call('sync.now');
    for (const who of [an, binh]) {
      const doc = (await read(who, first)) as { headers: { name: string }[]; description: string };
      expect(doc.headers.map(({ name }) => name)).toEqual(['X-An']);
      expect(doc.description).toBe('ghi chú của máy hai');
      expect((await who.call('sync.state')).questions).toBe(0);
    }
    await expect(status(page)).toContainText('Synced');
  },
);

/** Only sends when the test says, so the order of two machines' sends does not depend on their speed. */
async function byHand(...machines: Machine[]) {
  for (const who of machines) {
    await who.call('sync.setMode', { mode: 'manual' });
    // Waits for a background round possibly still running.
    await who.call('sync.now');
  }
}

/** Both machines change the address, machine two sends later so the question arises there. */
async function clash(an: Machine, binh: Machine, id: string, round: number) {
  await change(an, id, { url: `https://an.test/${round}` });
  await change(binh, id, { url: `https://binh.test/${round}` });
  await an.call('sync.now');
  await binh.call('sync.now');
  await an.call('sync.now');
}

second(
  'cùng sửa địa chỉ thì hỏi ở cả hai máy, chọn ở một máy là xong',
  async ({ bridge, page, workspace, sync, second }) => {
    const { an, binh, first } = await pair({ bridge, page, workspace }, sync, second);
    await byHand(an, binh);
    await clash(an, binh, first, 1);
    await expect(status(page)).toContainText('1 conflict');
    await expect(status(binh.page)).toContainText('1 conflict');

    await tree(page, /Cửa hàng 📚/).click();
    await tree(page, /Danh sách sách/).dblclick();
    await page.getByRole('button', { name: 'Review' }).click();
    const dialog = questionDialog(page);
    await expect(dialog).toContainText('binh.test/1');
    await expect(dialog).toContainText('an.test/1');
    await dialog.getByRole('button', { name: 'Use other' }).click();
    await expect(page.getByRole('combobox', { name: 'URL' })).toHaveValue('https://an.test/1');
    await page.getByRole('button', { name: 'Undo' }).click();
    await expect(page.getByRole('combobox', { name: 'URL' })).toHaveValue('https://binh.test/1');
    await status(page)
      .getByRole('button', { name: /conflict/i })
      .click();
    await questionDialog(page).getByRole('button', { name: 'Keep current' }).click();
    await an.call('sync.now');
    await binh.call('sync.now');
    await expect(status(binh.page)).not.toContainText(/conflict/i);
    expect(await url(binh, first)).toBe('https://binh.test/1');

    await clash(an, binh, first, 2);
    await status(page)
      .getByRole('button', { name: /conflict/i })
      .click();
    await questionDialog(page).getByRole('button', { name: 'Merge manually' }).click();
    const editor = questionDialog(page).getByRole('textbox', { name: 'Merged version' });
    await editor.fill('name: Danh sách sách\nurl: https://ghep.test/2\n');
    await questionDialog(page).getByRole('button', { name: 'Use merged version' }).click();
    await expect(page.getByRole('combobox', { name: 'URL' })).toHaveValue('https://ghep.test/2');
    await an.call('sync.now');
    await binh.call('sync.now');
    expect(await url(binh, first)).toBe('https://ghep.test/2');

    await clash(an, binh, first, 3);
    await status(page)
      .getByRole('button', { name: /conflict/i })
      .click();
    await questionDialog(page).getByRole('button', { name: 'Keep both' }).click();
    await expect(tree(page, /Danh sách sách \(.*copy\)/)).toBeVisible();
    await an.call('sync.now');
    await binh.call('sync.now');
    await binh.page
      .getByRole('treeitem', { name: /Cửa hàng 📚/ })
      .first()
      .click();
    await expect(tree(binh.page, /Danh sách sách \(.*copy\)/)).toBeVisible();
  },
);

second(
  'hai chỗ cần chọn thì trả lời hết chỉ bằng phím Enter',
  async ({ bridge, page, workspace, sync, second }) => {
    const { an, binh, collection, first } = await pair({ bridge, page, workspace }, sync, second);
    const nodes = (await an.call('workspace.tree')).nodes;
    const other = nodes[collection]?.children.find((id) => id !== first) ?? '';
    await byHand(an, binh);
    await change(an, other, { url: 'https://an.test/don' });
    await change(binh, other, { url: 'https://binh.test/don' });
    await clash(an, binh, first, 1);
    await status(page)
      .getByRole('button', { name: /conflict/i })
      .click();
    const dialog = questionDialog(page);
    const keep = dialog.getByRole('button', { name: 'Keep current' });
    await expect(dialog).toContainText('1 of 2');
    await expect(keep).toBeFocused();
    await page.keyboard.press('Enter');
    await expect(dialog).not.toContainText('1 of 2');
    await expect(keep).toBeFocused();
    // Changing your mind right in the dialog: back to the item just chosen, keys on the primary button.
    await dialog.getByRole('button', { name: 'Undo' }).click();
    await expect(dialog).toContainText('1 of 2');
    await expect(keep).toBeFocused();
    await page.keyboard.press('Enter');
    await expect(dialog).not.toContainText('1 of 2');
    await expect(keep).toBeFocused();
    await page.keyboard.press('Enter');
    await expect(dialog).toBeHidden();
    await expect(status(page)).not.toContainText(/conflict/i);
  },
);

second(
  'đụng ở địa chỉ và header thì chọn riêng từng chỗ, thấy trước kết quả, cả hai máy ra như nhau',
  async ({ bridge, page, workspace, sync, second }) => {
    const { an, binh, first } = await pair({ bridge, page, workspace }, sync, second);
    const trace = (value: string) => ({ headers: [{ name: 'X-Trace', value }] });
    await change(an, first, trace('goc'));
    await an.call('sync.now');
    await binh.call('sync.now');
    await byHand(an, binh);
    await change(an, first, { url: 'https://an.test/1', ...trace('cua-an') });
    await change(binh, first, { url: 'https://binh.test/1', ...trace('cua-binh') });
    await an.call('sync.now');
    await binh.call('sync.now');
    await an.call('sync.now');

    await status(page)
      .getByRole('button', { name: /conflict/i })
      .click();
    const dialog = questionDialog(page);
    const place = (name: string) => dialog.getByRole('radiogroup', { name });
    // The version in use is the other machine's, since it sent later.
    await expect(place('URL').getByRole('radio').first()).toBeChecked();
    const result = dialog.getByRole('region', { name: 'Merge result' });
    await expect(result).toContainText('0 of 2');

    // By keys only: go to the second place, arrows switch version, then back to the primary button.
    await place('Headers › X-Trace').getByRole('radio').first().focus();
    const footer = dialog.getByRole('button', { name: 'Use merge result' });
    const before = await footer.boundingBox();
    await page.keyboard.press('ArrowRight');
    await expect(place('Headers › X-Trace').getByRole('radio').last()).toBeChecked();
    await expect(result).toContainText('cua-an');
    await expect(result).toContainText('1 of 2');
    expect(await footer.boundingBox()).toEqual(before);
    await footer.press('Enter');
    await expect(dialog).toBeHidden();

    await an.call('sync.now');
    await binh.call('sync.now');
    for (const who of [an, binh]) {
      const doc = (await read(who, first)) as { url: string; headers: { value: string }[] };
      expect(doc.url).toBe('https://binh.test/1');
      expect(doc.headers.map(({ value }) => value)).toEqual(['cua-an']);
      expect((await who.call('sync.state')).questions).toBe(0);
    }
  },
);

second(
  'xóa folder ở máy này in lúc máy kia thêm vào đó thì folder còn',
  async ({ bridge, page, workspace, sync, second }) => {
    const { an, binh, collection } = await pair({ bridge, page, workspace }, sync, second);
    const folder = await an.add({ kind: 'folder', name: 'Đơn hàng' } as Doc, {
      parent: collection,
    });
    await byHand(an, binh);
    await an.call('sync.now');
    await binh.call('sync.now');
    await an.call('item.remove', { ids: [folder] });
    await binh.add(request('Hủy đơn', 'https://a.test/huy'), { parent: folder });
    await an.call('sync.now');
    await binh.call('sync.now');
    await an.call('sync.now');
    for (const who of [an, binh]) {
      const nodes = (await who.call('workspace.tree')).nodes;
      expect(nodes[folder]?.children).toHaveLength(1);
    }
    await openPanel(page);
    await expect(panel(page)).toContainText('Đơn hàng');
  },
);

second(
  'xóa thư mục collections bằng tay thì dừng lại hỏi, lấy lại được như cũ',
  async ({ bridge, page, workspace, sync, second }) => {
    const { an, binh, collection } = await pair({ bridge, page, workspace }, sync, second);
    for (let at = 0; at < 9; at += 1) {
      await an.add(request(`Request số ${at}`, 'https://a.test'), { parent: collection });
    }
    await an.call('sync.now');
    await rm(join(an.path, 'collections'), { recursive: true });
    await expect(status(page)).toContainText('12 missing items', { timeout: 20_000 });
    await openPanel(page);
    await panel(page).getByRole('button', { name: 'Review' }).click();
    const dialog = page.getByRole('dialog', { name: '12 items are missing from this machine' });
    await expect(dialog).toContainText('Request số 3');
    await dialog.getByRole('button', { name: 'Restore 12 items' }).click();
    await expect(panel(page)).toContainText('Restored Request số 3');
    await showCollections(page);
    await expect(tree(page, /Cửa hàng 📚/)).toBeVisible();
    await expect(status(page)).toContainText('Synced');
    await binh.call('sync.now');
    expect(Object.keys((await binh.call('workspace.tree')).nodes).length).toBeGreaterThan(11);
  },
);

second(
  'server bị chép đè bản cũ thì việc làm sau đó tự lên lại',
  async ({ bridge, page, workspace, sync, second }) => {
    const { an, binh, first } = await pair({ bridge, page, workspace }, sync, second);
    await sync.stop();
    const putBack = await sync.keepCopy();
    await sync.start();
    await change(an, first, { url: 'https://a.test/sau-khi-chep' });
    await an.call('sync.now');
    await binh.call('sync.now');
    await sync.stop();
    await putBack();
    await sync.start();
    await an.call('sync.now');
    await binh.call('sync.now');
    expect(await url(an, first)).toBe('https://a.test/sau-khi-chep');
    expect(await url(binh, first)).toBe('https://a.test/sau-khi-chep');
    expect((await an.call('sync.state')).questions).toBe(0);
  },
);

second(
  'chứng chỉ của server đổi thì dừng, nói rõ, không gửi gì',
  async ({ bridge, page, workspace, sync, second }) => {
    const { an, first } = await pair({ bridge, page, workspace }, sync, second);
    await sync.stop();
    await sync.changeCertificate();
    await sync.start();
    await change(an, first, { url: 'https://a.test/khong-duoc-gui' });
    await expect(status(page)).toContainText('Sync stopped', { timeout: 30_000 });
    await openPanel(page);
    await expect(panel(page)).toContainText('is not the one you connected to');
    expect((await an.call('sync.state')).pending).toBe(1);
  },
);

/** How many files in the folder carry `text`. */
async function carrying(folder: string, text: string): Promise<number> {
  let found = 0;
  for (const entry of await readdir(folder, { recursive: true })) {
    if (!entry.endsWith('.yaml')) continue;
    // A file can be renamed between listing and reading.
    const body = await readFile(join(folder, entry), 'utf8').catch(() => '');
    if (body.includes(text)) found += 1;
  }
  return found;
}

test('an app killed while receiving 200 files reopens without asking about things nobody typed', async ({
  bridge,
  page,
  workspace,
  sync,
}) => {
  test.setTimeout(120_000);
  const an = await machine(bridge, page, workspace.path);
  const server = await signIn(an, sync);
  const collection = await an.add({ kind: 'collection', name: 'Nhiều' } as Doc);
  const ids: string[] = [];
  for (let at = 0; at < 200; at += 1) {
    ids.push(await an.add(request(`Số ${at}`, 'https://cu.test'), { parent: collection }));
  }
  await an.call('sync.connect', { server });
  const spaces = await an.call('remote.workspaces', { server });
  const shared = spaces.find(({ name }) => name === 'Cửa hàng sách')?.id ?? '';

  const home = await mkdtemp(join(tmpdir(), 'apivo-e2e-'));
  let binh = await startBridge(home);
  const peeked = await binh.call('remote.peek', { text: sync.invite });
  const signed = await binh.call('remote.signIn', {
    server: peeked.server,
    address: peeked.address,
    pin: peeked.pin,
    login: sync.login,
    password: sync.password,
    stay: true,
  });
  const path = join(home, 'tai-ve');
  const spare = await binh.call('workspace.create', { path: join(home, 'nhap'), name: 'Nháp' });
  await binh.call('sync.checkout', { server: signed.id, workspace: shared, path }, spare.id);
  const opened = await binh.call('workspace.open', { path });
  await binh.call('sync.setMode', { mode: 'manual' }, opened.id);

  for (const id of ids) await change(an, id, { url: 'https://moi.test' });
  await an.call('sync.now');
  const receiving = binh.call('sync.now', {}, opened.id).catch(() => null);
  await expect
    .poll(() => carrying(path, 'moi.test'), { intervals: [1], timeout: 20_000 })
    .toBeGreaterThan(0);
  await binh.kill();
  await receiving;
  // If it cannot be killed mid-write this test proves nothing.
  expect(await carrying(path, 'moi.test')).toBeLessThan(200);

  binh = await startBridge(home);
  const again = await binh.call('workspace.open', { path });
  await binh.call('sync.setMode', { mode: 'manual' }, again.id);
  const state = await binh.call('sync.now', {}, again.id);
  expect(state.questions).toBe(0);
  expect(state.pending).toBe(0);
  expect(await carrying(path, 'moi.test')).toBe(200);
  await an.call('sync.now');
  expect((await an.call('sync.state')).questions).toBe(0);
  await binh.stop();
  await rm(home, { recursive: true, force: true });
});

second(
  'cửa sổ hẹp, nền tối, tiếng Anh vẫn dùng được khung và hộp chọn',
  async ({ bridge, page, workspace, sync, second }) => {
    const { an, binh, first } = await pair({ bridge, page, workspace }, sync, second);
    await byHand(an, binh);
    await clash(an, binh, first, 1);
    const settings = await bridge.call('settings.get');
    await bridge.call('settings.set', {
      settings: { ...settings, theme: 'dark', language: 'en' },
    });
    await page.setViewportSize({ width: 880, height: 700 });
    await page.reload();
    await page
      .getByRole('contentinfo')
      .getByRole('button', { name: /conflict/ })
      .click();
    const dialog = page.getByRole('dialog', { name: /Resolve conflict in/ });
    await dialog.getByRole('button', { name: 'Keep current' }).click();
    await expect(dialog).toBeHidden();
    await expect(page.getByRole('contentinfo')).toContainText('unsent');
  },
);

second(
  'monitor và file proto đi theo workspace, máy này xóa thì máy kia lấy lại được từ khung',
  async ({ bridge, page, workspace, sync, second }) => {
    const { an, binh, collection } = await pair({ bridge, page, workspace }, sync, second);
    const content = Buffer.from('syntax = "proto3";\nmessage Order {}\n').toString('base64');
    await an.call('grpc.add', { files: [{ path: 'shop.proto', content }] });
    const nightly = 'Nightly check for every order of the shop 📚';
    const doc = { name: nightly, targets: [collection] };
    const monitor = await an.call('monitor.save', {
      doc: doc as Api['monitor.save']['params']['doc'],
      enable: false,
    });
    await an.call('sync.now');
    await openPanel(binh.page);
    await expect(panel(binh.page)).toContainText(`Received ${nightly}`);
    await expect(panel(binh.page)).toContainText('Received proto/shop.proto');
    const proto = join(binh.path, 'proto/shop.proto');
    expect(await readFile(proto, 'utf8')).toContain('message Order');

    await an.call('monitor.remove', { id: monitor.id });
    await rm(join(an.path, 'proto/shop.proto'));
    await an.call('sync.now');
    // In a narrow pane a row wraps: cutting the tail loses exactly the words saying what happened.
    const line = panel(binh.page).getByText(`${nightly} was deleted`);
    await expect(line).toBeVisible();
    await binh.page.setViewportSize({ width: 880, height: 640 });
    expect(await line.evaluate((words) => words.scrollWidth - words.clientWidth)).toBe(0);
    for (const name of [nightly, 'proto/shop.proto']) {
      const back = panel(binh.page).getByRole('button', { name: `Bring back ${name}` });
      await back.click();
      await expect(back).toBeHidden();
    }
    expect(await readFile(proto, 'utf8')).toContain('message Order');
    await an.call('sync.now');
    await expect
      .poll(async () => (await an.call('monitor.list')).filter((one) => !one.removedAt).length)
      .toBe(1);
    await expect.poll(() => readdir(join(an.path, 'proto'))).toContain('shop.proto');
  },
);

const asking = second.extend({ bridge: fakeAgentBridge });

asking(
  'the question can be put to an agent, and the choice stays with the user',
  async ({ bridge, page, workspace, sync, second }) => {
    const { an, binh, first } = await pair({ bridge, page, workspace }, sync, second);
    await byHand(an, binh);
    await clash(an, binh, first, 1);
    const home = join(bridge.folder, 'data/agents/work', an.id);
    await mkdir(home, { recursive: true });
    const replies = [
      {
        to: 'sync conflict',
        steps: ['call read_result {"id":"$conflict"}', 'say They differ in the URL.'],
      },
    ];
    await writeFile(join(home, 'fake-agent.json'), JSON.stringify({ replies }));
    await expect(status(page)).toContainText('1 conflict');
    await status(page)
      .getByRole('button', { name: /conflict/i })
      .click();
    await questionDialog(page).getByRole('button', { name: 'Ask AI' }).click();
    await expect(questionDialog(page)).toBeHidden();
    const chat = page.getByRole('complementary', { name: 'AI chat' });
    await answerInChat(chat, 'Ask before changes');
    await expect(conversation(chat)).toContainText('They differ in the URL.');
    await expect(conversation(chat)).toContainText('Sends nothing');
    await expect(conversation(chat).getByRole('img', { name: 'Done' })).toBeVisible();
    await chat.getByRole('button', { name: 'Back to the conflict' }).click();
    await expect(questionDialog(page)).toContainText('an.test/1');
    expect((await binh.call('sync.state')).questions).toBe(1);
  },
);
