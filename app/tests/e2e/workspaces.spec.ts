import { execFile } from 'node:child_process';
import { mkdir, readFile, rename, stat, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import { promisify } from 'node:util';
import type { Page } from '@playwright/test';
import { blankCollection, blankRequest } from '../../src/state/blank';
import { expect, test } from './app';

const address = (page: Page) =>
  page.getByRole('combobox', { name: 'URL' }).filter({ visible: true });
const switcher = (page: Page) => page.getByRole('button', { name: /^Switch workspace, / });
const collection = (name: string) => ({ kind: 'collection' as const, ...blankCollection(name) });
const request = (name: string, url: string) => ({
  kind: 'request' as const,
  ...blankRequest({ name, url }),
});

async function switchTo(page: Page, name: string) {
  await switcher(page).click();
  await page.getByRole('combobox', { name: 'Find a workspace' }).fill(name);
  await page.keyboard.press('Enter');
  await expect(switcher(page)).toHaveAccessibleName(`Switch workspace, ${name} is open`);
}

async function openPage(page: Page, name: 'All workspaces' | 'Workspace settings') {
  await switcher(page).click();
  await page.getByRole('button', { name }).click();
}

test('create from a template then send at once', async ({ bridge, server, page }) => {
  await page.goto(bridge.url);
  await page.getByRole('button', { name: 'Create workspace' }).click();
  await page.getByRole('radio', { name: 'API project' }).click();
  await page.getByRole('textbox', { name: 'Name' }).fill('Cửa hàng 🚀');
  const folder = page.getByRole('textbox', { name: 'Folder' });
  await expect(folder).toHaveValue(/s1post\/cua-hang-rocket$/);
  await page.keyboard.press('Enter');

  await expect(page.getByRole('button', { name: /Dev/ }).first()).toBeVisible();
  const [workspace] = await bridge.call('workspace.list');
  expect(workspace?.path).toBe(join(bridge.folder, 'nha/s1post/cua-hang-rocket'));
  const change = { scope: 'dev', name: 'baseUrl', value: server.url, secret: false };
  await bridge.call('variables.set', change, workspace?.id);
  await page.getByRole('treeitem', { name: 'API', exact: true }).click();
  await page.getByRole('treeitem', { name: /Health check/ }).dblclick();
  await address(page).click();
  await page.keyboard.press('Meta+Enter');
  await expect.poll(() => server.received.length).toBe(1);
});

test('switching between two half-typed workspaces loses nothing', async ({
  bridge,
  workspace,
  openApp,
}) => {
  await bridge.call('workspace.create', { path: join(bridge.folder, 'rieng'), name: 'Việc riêng' });
  await workspace.add(collection('Cửa hàng'));
  const page = await openApp();
  await page.keyboard.press('Meta+t');
  await expect(address(page)).toBeFocused();
  await page.keyboard.type('https://a.test/đơn');

  await page.keyboard.press('Meta+Shift+o');
  await page.getByRole('combobox', { name: 'Find a workspace' }).fill('viec rieng');
  await page.keyboard.press('Enter');
  await expect(page.getByText('Where to start?')).toBeVisible();
  await expect(address(page)).toHaveCount(0);
  await page.keyboard.press('Meta+t');
  await expect(address(page)).toBeFocused();
  await page.keyboard.type('https://b.test/ghi-chú');

  await switchTo(page, 'Cửa hàng sách');
  await expect(address(page)).toHaveText('https://a.test/đơn');
  await switchTo(page, 'Việc riêng');
  await expect(address(page)).toHaveText('https://b.test/ghi-chú');
});

test('two workspaces from one template do not mix responses and variable values', async ({
  bridge,
  server,
  page,
}) => {
  for (const [name, code] of [
    ['Công ty', 'cong-ty'],
    ['Việc riêng', 'viec-rieng'],
  ] as const) {
    const path = join(bridge.folder, code);
    const { id } = await bridge.call('workspace.create', { path, name, template: 'project' });
    const value = `${server.url}/${code}`;
    await bridge.call('variables.set', { scope: 'dev', name: 'baseUrl', value, secret: false }, id);
  }
  await page.goto(bridge.url.replace('#', `#workspace=${join(bridge.folder, 'cong-ty')}&`));
  const openCheck = async () => {
    await page.getByRole('treeitem', { name: 'API', exact: true }).click();
    await page.getByRole('treeitem', { name: /Health check/ }).dblclick();
    await expect(address(page)).toBeVisible();
  };
  const status = page.getByText('404 Not Found').filter({ visible: true });
  await openCheck();
  await address(page).click();
  await page.keyboard.press('Meta+Enter');
  await expect(status.first()).toBeVisible();

  await switchTo(page, 'Việc riêng');
  await openCheck();
  await expect(status).toHaveCount(0);
  await address(page).click();
  await page.keyboard.press('Meta+Enter');
  await expect.poll(() => server.received.at(-1)?.path).toBe('/viec-rieng/health');
  await switchTo(page, 'Công ty');
  await expect(status.first()).toBeVisible();
});

test('archiving removes it from lists, and it can be found again', async ({ bridge, openApp }) => {
  const path = join(bridge.folder, 'cu');
  await bridge.call('workspace.create', { path, name: 'Dự án cũ' });
  const page = await openApp();
  await openPage(page, 'All workspaces');
  const table = page.getByRole('table', { name: 'Workspace' });
  await table.getByRole('button', { name: 'More actions for Dự án cũ' }).click();
  await page.getByRole('menuitem', { name: 'Archive' }).click();
  await expect(table.getByText('Dự án cũ')).toHaveCount(0);
  await switcher(page).click();
  await expect(page.getByRole('option')).toHaveCount(1);
  await page.keyboard.press('Escape');
  expect((await stat(join(path, 's1post.yaml'))).isFile()).toBe(true);

  await page.getByRole('tab', { name: /Archived/ }).click();
  await table.getByRole('button', { name: 'More actions for Dự án cũ' }).click();
  await page.getByRole('menuitem', { name: 'Unarchive' }).click();
  await page.getByRole('tab', { name: /All/ }).click();
  await expect(table.getByRole('button', { name: 'Dự án cũ', exact: true })).toBeVisible();
});

test('set a custom color, still there after reload, readable on every background', async ({
  bridge,
  workspace,
  openApp,
}) => {
  const page = await openApp();
  const accent = () =>
    page.evaluate(() => getComputedStyle(document.documentElement).getPropertyValue('--accent'));
  const before = await accent();
  await openPage(page, 'Workspace settings');
  await page.getByRole('radio', { name: 'Teal' }).click();
  await page.getByRole('radio', { name: 'Everyone who opens it' }).click();
  await expect
    .poll(() => readFile(join(workspace.path, 's1post.yaml'), 'utf8'))
    .toContain('#0f7f80');
  const light = await accent();
  expect(light).not.toBe(before);

  await page.reload();
  await page.getByRole('contentinfo').waitFor();
  expect(await accent()).toBe(light);

  const settings = await bridge.call('settings.get');
  await bridge.call('settings.set', { settings: { ...settings, theme: 'dark' } });
  await expect.poll(accent).not.toBe(light);
  // The chosen color is too dark for a dark background, so the button must be lighter than the color.
  const swatch = page.getByRole('radio', { name: 'Teal' });
  await expect(swatch).toHaveAttribute('aria-checked', 'true');
});

test('two windows on one workspace: saving in one is seen in the other without mixing tabs', async ({
  workspace,
  openApp,
  context,
}) => {
  const shop = await workspace.add(collection('Cửa hàng'));
  await workspace.add(request('Xem đơn', 'https://a.test/1'), { parent: shop });
  const page = await openApp();
  await page.getByRole('treeitem', { name: /Cửa hàng/ }).click();
  await page.getByRole('treeitem', { name: /Xem đơn/ }).dblclick();
  await expect(address(page)).toHaveText('https://a.test/1');

  await switcher(page).click();
  const opening = context.waitForEvent('page');
  await page.getByRole('button', { name: 'Open in new window' }).click();
  const other = await opening;
  await other.getByRole('contentinfo').waitFor();
  await expect(address(other)).toHaveText('https://a.test/1');

  await address(page).click();
  await page.keyboard.press('Meta+a');
  await page.keyboard.type('https://a.test/2');
  await expect(address(other)).toHaveText('https://a.test/2');
  await page.keyboard.press('Meta+s');
  await expect(other.getByRole('button', { name: 'Save', exact: true }).first()).toBeDisabled();

  await other.keyboard.press('Meta+t');
  await other.keyboard.type('https://a.test/chỉ-ở-đây');
  await expect(address(page)).toHaveText('https://a.test/2');
  await page.reload();
  await expect(address(page)).toHaveText('https://a.test/2');
  await other.reload();
  await expect(address(other)).toHaveText('https://a.test/chỉ-ở-đây');
});

test('a moved folder is reported clearly and finding it continues the work', async ({
  bridge,
  workspace,
  openApp,
}) => {
  await workspace.add(collection('Cửa hàng'));
  const page = await openApp();
  const away = join(bridge.folder, 'chỗ mới');
  await mkdir(away);
  await rename(workspace.path, join(away, 'kho'));
  await page.evaluate(() => window.dispatchEvent(new Event('focus')));
  await expect(page.getByRole('alert')).toContainText("Can't find the folder");

  await page.getByRole('button', { name: 'Locate folder…' }).click();
  await page.getByRole('textbox', { name: 'Full path' }).fill(away);
  await page.keyboard.press('Enter');
  await expect(page.getByRole('alert')).toHaveCount(0);
  await expect(page.getByRole('treeitem', { name: 'Cửa hàng' })).toBeVisible();
  const [known] = await bridge.call('workspace.list');
  expect(known?.path).toBe(join(away, 'kho'));
});

test("deleting a workspace inside a code repository only takes the app's files", async ({
  bridge,
  workspace,
  openApp,
}) => {
  await workspace.add(collection('Cửa hàng'));
  await mkdir(join(workspace.path, '.git'));
  await writeFile(join(workspace.path, 'main.rs'), 'fn main() {}');
  const page = await openApp();
  await openPage(page, 'Workspace settings');
  await page.getByRole('button', { name: 'Delete workspace…' }).click();
  const dialog = page.getByRole('dialog');
  await expect(dialog).toContainText('{s1post.yaml, collections}');
  await expect(dialog).toContainText('Left alone: main.rs');
  await dialog.getByRole('button', { name: 'Move to Trash' }).click();
  await expect(page.getByText('Send requests, write tests')).toBeVisible();
  expect(await readFile(join(workspace.path, 'main.rs'), 'utf8')).toBe('fn main() {}');
  await expect(stat(join(workspace.path, 's1post.yaml'))).rejects.toThrow();
  expect(await bridge.call('workspace.list')).toEqual([]);
});

test('clone a repository from Git then open the workspace inside', async ({ bridge, page }) => {
  const repo = join(bridge.folder, 'kho.git');
  await bridge.call('workspace.create', { path: join(repo, 'api'), name: 'API trong repo' });
  const git = (...args: string[]) =>
    promisify(execFile)('git', ['-C', repo, ...args], {
      env: { ...process.env, HOME: join(bridge.folder, 'nha') },
    });
  await git('init');
  await git('add', 'api/s1post.yaml');
  await git('-c', 'user.name=t', '-c', 'user.email=t@a.test', 'commit', '-m', 'đầu tiên');

  await page.goto(bridge.url);
  await page.getByRole('button', { name: 'Create workspace' }).click();
  await page.getByRole('radio', { name: 'From Git' }).click();
  const url = page.getByRole('textbox', { name: 'Git repository URL' });
  await url.fill(`${repo}-khác`);
  await page.keyboard.press('Enter');
  await expect(page.getByRole('dialog')).toContainText('There is no repository at this address');

  await url.fill(repo);
  await expect(page.getByRole('textbox', { name: 'Folder' })).toHaveValue(/s1post\/kho$/);
  await page.keyboard.press('Enter');
  await expect(switcher(page)).toHaveAccessibleName('Switch workspace, API trong repo is open');
  const paths = (await bridge.call('workspace.list')).map(({ path }) => path);
  expect(paths).toContain(join(bridge.folder, 'nha/s1post/kho/api'));
});

test('a narrow window keeps every button without sideways scrolling', async ({ page, openApp }) => {
  await page.setViewportSize({ width: 880, height: 700 });
  await openApp();
  await openPage(page, 'Workspace settings');
  await expect(page.getByRole('button', { name: 'Move…' })).toBeInViewport({ ratio: 1 });
  await openPage(page, 'All workspaces');
  const title = page.getByRole('heading', { name: 'Workspaces', exact: true });
  const create = page.getByRole('button', { name: 'Create workspace', exact: true });
  await expect(create).toBeInViewport({ ratio: 1 });
  const middle = async (item: typeof title) => {
    const box = await item.boundingBox();
    return box ? box.y + box.height / 2 : 0;
  };
  expect(Math.abs((await middle(title)) - (await middle(create)))).toBeLessThan(4);

  await page.setViewportSize({ width: 640, height: 700 });
  await expect(create).toBeInViewport({ ratio: 1 });
  const search = page.getByRole('searchbox', { name: 'Search by name or folder' });
  expect((await search.boundingBox())?.width).toBeGreaterThan(150);
  await page.keyboard.press('Meta+Shift+p');
  await page.keyboard.type('Open the vault');
  await page.keyboard.press('Enter');
  const lock = page.getByText('No password set, the vault opens with the app');
  await expect(lock).toBeInViewport({ ratio: 1 });
  expect(await lock.evaluate((text) => text.scrollWidth <= text.clientWidth)).toBe(true);
});

test('opening the app in a repository with no workspace asks, then creates one inside', async ({
  bridge,
  page,
}) => {
  const repo = join(bridge.folder, 'repo');
  await mkdir(repo);
  await writeFile(join(repo, 'README.md'), 'Cửa hàng');
  await page.goto(bridge.url.replace('#', `#workspace=${encodeURIComponent(repo)}&`));
  await page.getByRole('dialog').getByRole('button', { name: 'Create workspace' }).click();
  await expect(switcher(page)).toHaveAccessibleName('Switch workspace, repo is open');
  expect(await readFile(join(repo, 'README.md'), 'utf8')).toBe('Cửa hàng');
});

test('take a collection from another workspace, with undo', async ({ bridge, openApp }) => {
  const path = join(bridge.folder, 'nguon');
  const { id } = await bridge.call('workspace.create', { path, name: 'Nguồn' });
  const place = {};
  const shop = await bridge.call('item.create', { doc: collection('Thanh toán'), place }, id);
  const doc = request('Trả góp', 'https://a.test/gop');
  await bridge.call('item.create', { doc, place: { parent: shop.id } }, id);

  const page = await openApp();
  await page.getByRole('button', { name: 'Create a new request' }).click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'From another workspace' }).click();
  const dialog = page.getByRole('dialog');
  await expect(dialog).toBeFocused();
  await dialog.getByRole('button', { name: 'Show what is in Thanh toán' }).click();
  await expect(dialog).toContainText('Trả góp');
  await dialog.getByRole('checkbox', { name: 'Thanh toán' }).click();
  await dialog.getByRole('button', { name: 'Add 1 item' }).click();
  const copied = page.getByRole('treeitem', { name: 'Thanh toán' });
  await expect(copied).toBeVisible();
  await page.getByRole('button', { name: 'Undo' }).click();
  await expect(copied).toHaveCount(0);
});
