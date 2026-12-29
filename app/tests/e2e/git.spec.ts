import { execFileSync } from 'node:child_process';
import { mkdir, readFile, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import type { Api, RequestDoc } from '../../src/engine/api';
import { blankBody, blankCollection, blankField, blankRequest } from '../../src/state/blank';
import { expect, test } from './app';
import type { Bridge } from './bridge';

const IDENTITY =
  '[user]\n\tname = Người Thử\n\temail = thu@example.test\n[init]\n\tdefaultBranch = main\n';

/** The engine runs with a fake HOME, so its git and the test's read one config file. */
async function gitIn(bridge: Bridge) {
  const home = join(bridge.folder, 'nha');
  await mkdir(home, { recursive: true });
  const config = join(home, '.gitconfig');
  await writeFile(config, IDENTITY);
  const env = { ...process.env, HOME: home, GIT_CONFIG_GLOBAL: config, GIT_CONFIG_NOSYSTEM: '1' };
  return (dir: string, ...args: string[]) =>
    execFileSync('git', ['-C', dir, '-c', 'core.quotepath=false', ...args], {
      env,
      encoding: 'utf8',
    });
}

/** A workspace at `path`, with one collection and one request. */
async function workspaceAt(bridge: Bridge, path: string, server: string) {
  const { id } = await bridge.call('workspace.create', { path, name: 'Kho đơn hàng' });
  await bridge.call('state.set', { key: 'lastWorkspace', value: path, app: true });
  const call = <M extends keyof Api>(method: M, params?: Api[M]['params']) =>
    bridge.call(method, params, id);
  const add = async (doc: Api['item.create']['params']['doc'], parent?: string) =>
    (await call('item.create', { doc, place: parent ? { parent } : {} })).id;
  const collection = await add({ kind: 'collection', ...blankCollection('Cửa hàng') });
  const request = await add(
    { kind: 'request', ...blankRequest({ name: 'Tạo đơn', url: `${server}/echo` }) },
    collection,
  );
  const read = async () => (await call('item.read', { id: request })).doc as RequestDoc;
  const change = async (some: Partial<RequestDoc>) => {
    await call('item.save', { id: request, doc: { kind: 'request', ...(await read()), ...some } });
  };
  return { call, collection, request, read, change };
}

async function commitAll(page: Page, message: string) {
  await page.getByRole('textbox', { name: 'Commit message' }).fill(message);
  await page.getByRole('button', { name: /^Commit \d+ items?$/ }).click();
  await expect(page.getByText('No changes', { exact: true })).toBeVisible();
}

test("a workspace inside a code repository: changes by item, commit only takes the workspace's files", async ({
  openApp,
  workspace: _,
  server,
  bridge,
}) => {
  const git = await gitIn(bridge);
  const repo = join(bridge.folder, 'du-an');
  await mkdir(repo);
  git(repo, 'init', '--quiet');
  await writeFile(join(repo, 'main.py'), 'print(1)\n');
  git(repo, 'add', '.');
  git(repo, 'commit', '--quiet', '-m', 'code');
  const app = await workspaceAt(bridge, join(repo, 'api'), server.url);
  git(repo, 'add', 'api');
  git(repo, 'commit', '--quiet', '-m', 'workspace');
  await writeFile(join(repo, 'main.py'), 'print(2)\n');
  await writeFile(join(repo, 'ghi-chu.txt'), 'đã stage sẵn\n');
  git(repo, 'add', 'ghi-chu.txt');
  await app.change({ headers: [blankField({ name: 'X-Trace', value: '1' })] });

  const page = await openApp();
  await page.getByRole('button', { name: 'Git', exact: true }).click();
  await expect(page.getByText(/2 changed files outside the workspace/)).toBeVisible();
  await expect(page.getByText(/1 of them is already staged/)).toBeVisible();
  await page
    .getByRole('list', { name: 'Changes' })
    .getByRole('button', { name: /Tạo đơn/ })
    .first()
    .click();
  await expect(
    page.getByRole('button', { name: 'Headers: added X-Trace', exact: true }),
  ).toBeVisible();
  await expect(page.getByRole('region', { name: 'Compare versions' })).toContainText('X-Trace');

  await commitAll(page, 'Add a header X-Trace');
  const touched = git(repo, 'show', '--name-only', '--format=%s', 'HEAD').trim().split('\n');
  expect(touched[0]).toBe('Add a header X-Trace');
  expect(touched.slice(2).every((file) => file.startsWith('api/collections/'))).toBe(true);
  expect(git(repo, 'status', '--porcelain')).toBe('A  ghi-chu.txt\n M main.py\n');
});

test('two machines edit one request: different parts merge, the same part is chosen field by field', async ({
  openApp,
  workspace: _,
  server,
  bridge,
}) => {
  const git = await gitIn(bridge);
  const here = join(bridge.folder, 'may-nay');
  const app = await workspaceAt(bridge, here, server.url);
  const remote = join(bridge.folder, 'kho.git');
  git(bridge.folder, 'init', '--quiet', '--bare', remote);

  const page = await openApp();
  await page.getByRole('button', { name: 'Git', exact: true }).click();
  await page.getByRole('button', { name: 'Initialize Git' }).click();
  await commitAll(page, 'Start');
  await page.getByRole('button', { name: 'Add a remote…' }).click();
  await page.getByRole('dialog').getByRole('textbox').fill(remote);
  await page.getByRole('dialog').getByRole('button', { name: 'Save' }).click();
  await page.getByRole('button', { name: 'Push', exact: true }).click();
  await expect(page.getByText(/Pushed branch main to origin/)).toBeVisible();

  const there = join(bridge.folder, 'may-khac');
  git(bridge.folder, 'clone', '--quiet', remote, there);
  const { path } = await app.call('file.locate', { id: app.request });
  const colleague = async (from: string, to: string) => {
    git(there, 'pull', '--quiet');
    const text = await readFile(join(there, path), 'utf8');
    expect(text).toContain(from);
    await writeFile(join(there, path), text.replace(from, to));
    git(there, 'commit', '--quiet', '-a', '-m', 'đồng nghiệp sửa');
    git(there, 'push', '--quiet');
  };

  await colleague('/echo', '/echo?tu=dong-nghiep');
  await app.change({ method: 'PUT' });
  await commitAll(page, 'Đổi methods');
  await page.getByRole('button', { name: 'Pull', exact: true }).click();
  await expect(page.getByText('Merged 1 item changed on both sides')).toBeVisible();
  expect(await app.read()).toMatchObject({
    method: 'PUT',
    url: `${server.url}/echo?tu=dong-nghiep`,
  });
  await page.getByRole('button', { name: /^Push/ }).click();
  await expect(page.getByRole('button', { name: 'Push', exact: true })).toBeVisible();

  await colleague('tu=dong-nghiep', 'tu=ho');
  await app.change({ url: `${server.url}/echo?tu=minh` });
  await commitAll(page, 'Đổi địa chỉ');
  await page.getByRole('button', { name: 'Pull', exact: true }).click();
  const conflict = page.getByRole('region', { name: 'Tạo đơn' });
  await expect(conflict.getByText('tu=ho')).toBeVisible();
  await expect(conflict.getByText('tu=minh')).toBeVisible();
  await conflict.getByRole('radio', { name: 'Theirs' }).check();
  await conflict.getByRole('button', { name: 'Merge with these choices' }).click();
  await page.getByRole('button', { name: 'Finish merge' }).click();
  await expect(page.getByText('Merge finished')).toBeVisible();
  expect((await app.read()).url).toBe(`${server.url}/echo?tu=ho`);
  expect(git(here, 'status', '--porcelain')).toBe('');
});

test('without Git you can still view history, restore the first version and send the old body', async ({
  openApp,
  workspace,
  server,
}) => {
  const body = (text: string) => ({ ...blankBody(), type: 'text' as const, text });
  const collection = await workspace.add({ kind: 'collection', ...blankCollection('Cửa hàng') });
  const request = await workspace.add(
    {
      kind: 'request',
      ...blankRequest({
        name: 'Tạo đơn',
        method: 'POST',
        url: `${server.url}/echo`,
        body: body('bản một'),
      }),
    },
    { parent: collection },
  );
  for (const text of ['bản hai', 'bản ba', 'bản bốn']) {
    const { doc } = await workspace.call('item.read', { id: request });
    await workspace.call('item.save', { id: request, doc: { ...doc, body: body(text) } as never });
  }

  const page = await openApp();
  await page
    .getByRole('treeitem', { name: /Cửa hàng/ })
    .first()
    .click();
  await page.getByRole('treeitem', { name: /Tạo đơn/ }).click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Change history' }).click();
  const versions = page.getByRole('button', { name: /Body: content changed/ });
  await expect(versions).toHaveCount(1);
  // Three saves in a row merge into one version, on top of the creation.
  await page
    .getByRole('complementary')
    .getByRole('listitem')
    .last()
    .getByRole('button')
    .first()
    .click();
  const dialog = page.getByRole('dialog');
  await expect(dialog.getByRole('region', { name: 'Compare versions' })).toContainText('bản một');
  await dialog.getByRole('button', { name: 'Restore this version' }).click();
  await expect(page.getByText('Restored the old version')).toBeVisible();

  await page.getByRole('button', { name: 'Send', exact: true }).click();
  await expect.poll(() => server.received.at(-1)?.body).toBe('bản một');
});

test('create a data file beside the workspace by keyboard alone, unsaved text surviving a reload', async ({
  openApp,
  workspace,
  bridge,
}) => {
  const git = await gitIn(bridge);
  git(workspace.path, 'init', '--quiet');
  const page = await openApp();
  await page.keyboard.press('Meta+Shift+G');
  await expect(page.getByRole('button', { name: /^Commit \d+ items?$/ })).toBeVisible();
  await page.keyboard.press('Meta+Shift+P');
  await page.keyboard.type('Edit another file');
  await page.keyboard.press('Enter');
  await expect(page.getByRole('searchbox', { name: /Find a file/ })).toBeFocused();
  await page.keyboard.type('du-lieu/khách hàng.csv');
  await page.keyboard.press('Enter');
  const editor = page.getByRole('textbox', { name: 'du-lieu/khách hàng.csv' });
  await expect(editor).toBeFocused();
  await expect(
    page.getByRole('list', { name: 'Changes' }).getByText('du-lieu/khách hàng.csv'),
  ).toBeVisible();

  await page.keyboard.type('ten,diem');
  await expect(page.getByText('Unsaved').first()).toBeVisible();
  // Text is checked before being remembered, and remembering writes a tick late.
  await expect
    .poll(async () => JSON.stringify(await workspace.call('state.all')))
    .toContain('ten,diem');
  await openApp();
  await expect(editor).toContainText('ten,diem');
  await editor.click();
  await page.keyboard.press('Meta+s');
  await expect(page.getByText('File saved')).toBeVisible();
  expect(await readFile(join(workspace.path, 'du-lieu/khách hàng.csv'), 'utf8')).toBe('ten,diem');
});

test('a broken YAML file shows in Problems, and fixed in the app it works again', async ({
  openApp,
  workspace,
  server,
}) => {
  const collection = await workspace.add({ kind: 'collection', ...blankCollection('Cửa hàng') });
  const request = await workspace.add(
    { kind: 'request', ...blankRequest({ name: 'Tạo đơn', url: `${server.url}/echo` }) },
    { parent: collection },
  );
  const { path } = await workspace.call('file.locate', { id: request });
  const full = join(workspace.path, path);
  const good = await readFile(full, 'utf8');
  await writeFile(full, good.replace(`${server.url}/echo`, '{{host}}/echo'));

  const page = await openApp();
  await page.getByRole('button', { name: '1 problem' }).click();
  await expect(page.getByText('Broken file')).toBeVisible();
  await page.getByRole('button', { name: 'Edit file' }).click();
  const editor = page.getByRole('textbox', { name: path });
  await expect(editor).toContainText('{{host}}/echo');
  await editor.click();
  await page.keyboard.press('Meta+a');
  await page.keyboard.insertText(good);
  await expect(page.getByRole('list', { name: 'Things to fix in this file' })).toHaveCount(0);
  await page.keyboard.press('Meta+s');
  await expect(page.getByText('File saved')).toBeVisible();
  await expect(page.getByRole('button', { name: '1 problem' })).toHaveCount(0);
  expect(await readFile(full, 'utf8')).toBe(good);
  const { doc } = await workspace.call('item.read', { id: request });
  expect((doc as RequestDoc).url).toBe(`${server.url}/echo`);
});

test('deleting an unmerged branch asks first, and undo brings back the same commit', async ({
  openApp,
  workspace: _,
  server,
  bridge,
}) => {
  const git = await gitIn(bridge);
  const repo = join(bridge.folder, 'kho');
  await mkdir(repo);
  git(repo, 'init', '--quiet');
  await workspaceAt(bridge, join(repo, 'api'), server.url);
  git(repo, 'add', 'api');
  git(repo, 'commit', '--quiet', '-m', 'workspace');
  git(repo, 'switch', '--quiet', '-c', 'sua-gia');
  await writeFile(join(repo, 'api', 'note.txt'), 'giá mới\n');
  git(repo, 'add', '.');
  git(repo, 'commit', '--quiet', '-m', 'on the branch');
  const head = git(repo, 'rev-parse', 'sua-gia');
  git(repo, 'switch', '--quiet', 'main');
  const page = await openApp();
  await page.getByRole('button', { name: /^main/ }).first().click();
  const list = page.getByRole('dialog', { name: 'Switch or create a branch' });
  await list.getByRole('button', { name: 'Delete branch sua-gia' }).click();
  const confirm = page.getByRole('dialog', { name: 'Delete branch sua-gia?' });
  await expect(confirm).toContainText('not merged anywhere');
  await confirm.getByRole('button', { name: 'Delete branch' }).click();
  await expect(list.getByRole('button', { name: 'Delete branch sua-gia' })).toHaveCount(0);
  expect(git(repo, 'branch', '--list', 'sua-gia')).toBe('');
  await page.getByRole('button', { name: 'Undo' }).click();
  await expect.poll(() => git(repo, 'branch', '--list', 'sua-gia')).toContain('sua-gia');
  expect(git(repo, 'rev-parse', 'sua-gia')).toBe(head);
});
