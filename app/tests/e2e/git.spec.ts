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

/** Phần ruột chạy với HOME giả, nên git của nó và của test đọc cùng một file cấu hình. */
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

/** Một workspace ở `path`, có một collection và một request. */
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
  await page.getByRole('textbox', { name: 'Lời commit' }).fill(message);
  await page.getByRole('button', { name: /^Commit \d+ mục$/ }).click();
  await expect(page.getByText('Không có gì thay đổi')).toBeVisible();
}

test('workspace nằm trong repo code: xem đổi theo mục, commit chỉ lấy file của workspace', async ({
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
  await expect(page.getByText(/Repo còn 2 file đã đổi ở ngoài workspace/)).toBeVisible();
  await expect(page.getByText(/1 file trong đó đã stage sẵn/)).toBeVisible();
  await page
    .getByRole('list', { name: 'Thay đổi' })
    .getByRole('button', { name: /Tạo đơn/ })
    .first()
    .click();
  await expect(
    page.getByRole('button', { name: 'Headers: thêm X-Trace', exact: true }),
  ).toBeVisible();
  await expect(page.getByRole('region', { name: 'So hai bản' })).toContainText('X-Trace');

  await commitAll(page, 'Thêm header X-Trace');
  const touched = git(repo, 'show', '--name-only', '--format=%s', 'HEAD').trim().split('\n');
  expect(touched[0]).toBe('Thêm header X-Trace');
  expect(touched.slice(2).every((file) => file.startsWith('api/collections/'))).toBe(true);
  expect(git(repo, 'status', '--porcelain')).toBe('A  ghi-chu.txt\n M main.py\n');
});

test('hai máy sửa cùng request: khác phần thì tự ghép, cùng phần thì chọn từng trường', async ({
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
  await page.getByRole('button', { name: 'Khởi tạo Git' }).click();
  await commitAll(page, 'Bắt đầu');
  await page.getByRole('button', { name: 'Thêm remote…' }).click();
  await page.getByRole('dialog').getByRole('textbox').fill(remote);
  await page.getByRole('dialog').getByRole('button', { name: 'Lưu' }).click();
  await page.getByRole('button', { name: 'Push', exact: true }).click();
  await expect(page.getByText(/Đã đẩy nhánh main lên origin/)).toBeVisible();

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
  await commitAll(page, 'Đổi method');
  await page.getByRole('button', { name: 'Pull', exact: true }).click();
  await expect(page.getByText('Đã tự ghép 1 mục hai bên cùng sửa')).toBeVisible();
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
  await conflict.getByRole('radio', { name: 'Của bên kia' }).check();
  await conflict.getByRole('button', { name: 'Ghép theo lựa chọn' }).click();
  await page.getByRole('button', { name: 'Hoàn tất ghép' }).click();
  await expect(page.getByText('Đã ghép xong')).toBeVisible();
  expect((await app.read()).url).toBe(`${server.url}/echo?tu=ho`);
  expect(git(here, 'status', '--porcelain')).toBe('');
});

test('không có Git vẫn xem lại lịch sử, đưa về bản đầu rồi gửi đúng body cũ', async ({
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
  await page.getByRole('menuitem', { name: 'Lịch sử thay đổi' }).click();
  const versions = page.getByRole('button', { name: /Body: đổi nội dung/ });
  await expect(versions).toHaveCount(1);
  // Ba lần lưu liền nhau gộp thành một bản, đứng trên bản lúc tạo.
  await page
    .getByRole('complementary')
    .getByRole('listitem')
    .last()
    .getByRole('button')
    .first()
    .click();
  const dialog = page.getByRole('dialog');
  await expect(dialog.getByRole('region', { name: 'So hai bản' })).toContainText('bản một');
  await dialog.getByRole('button', { name: 'Đưa về bản này' }).click();
  await expect(page.getByText('Đã đưa về bản cũ')).toBeVisible();

  await page.getByRole('button', { name: 'Gửi', exact: true }).click();
  await expect.poll(() => server.received.at(-1)?.body).toBe('bản một');
});

test('tạo file dữ liệu cạnh workspace chỉ bằng bàn phím, chữ chưa lưu qua được lần tải lại', async ({
  openApp,
  workspace,
  bridge,
}) => {
  const git = await gitIn(bridge);
  git(workspace.path, 'init', '--quiet');
  const page = await openApp();
  await page.keyboard.press('Meta+Shift+G');
  await expect(page.getByRole('button', { name: /^Commit \d+ mục$/ })).toBeVisible();
  await page.keyboard.press('Meta+Shift+P');
  await page.keyboard.type('Sửa file khác');
  await page.keyboard.press('Enter');
  await expect(page.getByRole('searchbox', { name: /Tìm file/ })).toBeFocused();
  await page.keyboard.type('du-lieu/khách hàng.csv');
  await page.keyboard.press('Enter');
  const editor = page.getByRole('textbox', { name: 'du-lieu/khách hàng.csv' });
  await expect(editor).toBeFocused();
  await expect(
    page.getByRole('list', { name: 'Thay đổi' }).getByText('du-lieu/khách hàng.csv'),
  ).toBeVisible();

  await page.keyboard.type('ten,diem');
  await expect(page.getByText('Chưa lưu').first()).toBeVisible();
  // Chữ được soát rồi mới nhớ lại, và chỗ nhớ ghi trễ một nhịp.
  await expect
    .poll(async () => JSON.stringify(await workspace.call('state.all')))
    .toContain('ten,diem');
  await openApp();
  await expect(editor).toContainText('ten,diem');
  await editor.click();
  await page.keyboard.press('Meta+s');
  await expect(page.getByText('Đã lưu file')).toBeVisible();
  expect(await readFile(join(workspace.path, 'du-lieu/khách hàng.csv'), 'utf8')).toBe('ten,diem');
});

test('file YAML hỏng hiện ở Vấn đề, sửa ngay trong app là dùng lại được', async ({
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
  await page.getByRole('button', { name: '1 vấn đề' }).click();
  await expect(page.getByText('File hỏng')).toBeVisible();
  await page.getByRole('button', { name: 'Sửa file' }).click();
  const editor = page.getByRole('textbox', { name: path });
  await expect(editor).toContainText('{{host}}/echo');
  await editor.click();
  await page.keyboard.press('Meta+a');
  await page.keyboard.insertText(good);
  await expect(page.getByRole('list', { name: 'Chỗ cần sửa trong file' })).toHaveCount(0);
  await page.keyboard.press('Meta+s');
  await expect(page.getByText('Đã lưu file')).toBeVisible();
  await expect(page.getByRole('button', { name: '1 vấn đề' })).toHaveCount(0);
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
  const list = page.getByRole('dialog', { name: 'Chuyển hoặc tạo nhánh' });
  await list.getByRole('button', { name: 'Xóa nhánh sua-gia' }).click();
  const confirm = page.getByRole('dialog', { name: 'Xóa nhánh sua-gia?' });
  await expect(confirm).toContainText('chưa gộp vào đâu cả');
  await confirm.getByRole('button', { name: 'Xóa nhánh' }).click();
  await expect(list.getByRole('button', { name: 'Xóa nhánh sua-gia' })).toHaveCount(0);
  expect(git(repo, 'branch', '--list', 'sua-gia')).toBe('');
  await page.getByRole('button', { name: 'Hoàn tác' }).click();
  await expect.poll(() => git(repo, 'branch', '--list', 'sua-gia')).toContain('sua-gia');
  expect(git(repo, 'rev-parse', 'sua-gia')).toBe(head);
});
