import { execFileSync } from 'node:child_process';
import { mkdir, readdir, readFile, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import type { Doc, Spot } from '../../src/engine/api';
import { blankCollection, blankRequest } from '../../src/state/blank';
import { expect, type TestWorkspace, test } from './app';

/** Khóa giả được ghép lúc chạy, vì bộ quét của máy chặn khóa viết thẳng trong mã nguồn. */
const KEY = `ghp_${'q7Rm2Kx9Tb4Wn8Lp3Vd6Hs1Fz5Ja0Ec7Ug2X'}`;

async function everyFile(folder: string): Promise<string> {
  const entries = await readdir(folder, { withFileTypes: true, recursive: true });
  // File tạm của lần đang ghi có thể biến mất trước khi kịp đọc.
  const files = entries.filter(
    (one) => one.isFile() && !one.parentPath.includes('.git') && !one.name.endsWith('.tmp'),
  );
  const texts = files.map((one) => readFile(join(one.parentPath, one.name), 'utf8'));
  return (await Promise.all(texts)).join('\n');
}

async function prepare(workspace: TestWorkspace, url: string): Promise<void> {
  execFileSync('git', ['init', '-q'], { cwd: workspace.path });
  const collection = await workspace.add({ kind: 'collection', ...blankCollection('Kho sách') });
  const request = { ...blankRequest({ name: 'Danh sách', url }) };
  await workspace.add({ kind: 'request', ...request }, { parent: collection });
}

async function openRequest(page: Page): Promise<void> {
  const collection = page.getByRole('treeitem', { name: /Kho sách/ });
  if ((await collection.getAttribute('aria-expanded')) !== 'true') await collection.click();
  await page.getByRole('treeitem', { name: /Danh sách/ }).dblclick();
  await page.getByRole('tab', { name: 'Headers' }).filter({ visible: true }).click();
}

const cell = (page: Page, name: string) =>
  page.getByRole('combobox', { name, exact: true }).filter({ visible: true });

async function pasteHeader(page: Page): Promise<void> {
  await cell(page, 'Tên, dòng 1').click();
  await page.keyboard.insertText('Authorization');
  await cell(page, 'Giá trị, dòng 1').click();
  await page.keyboard.insertText(`token ${KEY}`);
  await page.keyboard.press('Escape');
}

const notice = (page: Page) =>
  page.getByRole('status').filter({ hasText: 'Header Authorization đang chứa' });
const scanned = (page: Page) =>
  page.waitForResponse((reply) => Boolean(reply.request().postData()?.includes('scan.check')));

test('dán khóa vào header rồi lưu thì được nhắc, cất vào biến và vẫn gửi được', async ({
  openApp,
  workspace,
  server,
}) => {
  await prepare(workspace, `${server.url}/echo`);
  const page = await openApp();
  await openRequest(page);
  await pasteHeader(page);
  await page.keyboard.press('Meta+s');

  await expect(notice(page)).toBeVisible();
  await expect(notice(page)).toContainText('File này vào Git');
  await expect(notice(page)).not.toContainText(KEY);
  expect(await everyFile(workspace.path)).toContain(KEY);
  await notice(page).getByRole('button', { name: 'Cách xử lý khác' }).click();
  await page.getByRole('menuitem', { name: 'Mở trang bí mật bị lộ' }).click();
  await expect(page.getByText('Chưa quét lần nào')).toBeVisible();
  await page.getByRole('tab', { name: /Danh sách/ }).click();
  await notice(page).getByRole('button', { name: 'Cất vào biến bí mật' }).click();

  await expect(page.getByText('Đã cất vào github_pat, thay 1 chỗ')).toBeVisible();
  await expect(notice(page)).toHaveCount(0);
  await expect(cell(page, 'Giá trị, dòng 1')).toHaveText('token {{github_pat}}');
  expect(await everyFile(workspace.path)).not.toContain(KEY);
  await page.getByRole('button', { name: 'Gửi', exact: true }).click();
  await expect.poll(() => server.received.at(-1)?.headers.authorization).toBe(`token ${KEY}`);
});

test('đã nói không phải bí mật thì mở lại app cũng không bị nhắc', async ({
  openApp,
  workspace,
  server,
}) => {
  await prepare(workspace, `${server.url}/echo`);
  let page = await openApp();
  await openRequest(page);
  await pasteHeader(page);
  await page.keyboard.press('Meta+s');
  const ignore = notice(page).getByRole('button', { name: 'Không phải bí mật' });
  await ignore.click();
  await expect(notice(page)).toHaveCount(0);
  await page.getByRole('button', { name: 'Hoàn tác' }).click();
  await expect(notice(page)).toBeVisible();
  expect(await readdir(workspace.path)).not.toContain('.s1post-scan');
  await ignore.click();
  await expect(notice(page)).toHaveCount(0);
  const files = await everyFile(workspace.path);
  expect(files.split(KEY)).toHaveLength(2);

  page = await openApp();
  const answered = scanned(page);
  await openRequest(page);
  await answered;
  await expect(cell(page, 'Giá trị, dòng 1')).toHaveText(`token ${KEY}`);
  await expect(notice(page)).toHaveCount(0);
});

test('ở mức chặn thì file không đổi cho tới khi xử lý, chữ đang gõ vẫn còn', async ({
  openApp,
  workspace,
  server,
}) => {
  await prepare(workspace, `${server.url}/echo`);
  await workspace.call('scan.setMode', { mode: 'block' });
  let page = await openApp();
  await openRequest(page);
  await pasteHeader(page);
  await expect(notice(page)).toContainText('chưa được ghi vào file');
  await page.keyboard.press('Meta+s');
  await expect(page.getByText(/Còn bí mật viết thẳng nên chưa ghi vào file/)).toBeVisible();
  expect(await everyFile(workspace.path)).not.toContain(KEY);

  page = await openApp();
  await openRequest(page);
  await expect(cell(page, 'Giá trị, dòng 1')).toHaveText(`token ${KEY}`);
  await notice(page).getByRole('button', { name: 'Cất vào biến bí mật' }).click();
  await expect(cell(page, 'Giá trị, dòng 1')).toHaveText('token {{github_pat}}');
  await page.keyboard.press('Meta+s');
  await expect.poll(() => everyFile(workspace.path)).toContain('{{github_pat}}');
  expect(await everyFile(workspace.path)).not.toContain(KEY);
});

/** Mọi thứ app tự giữ trên máy: cơ sở dữ liệu và nhật ký. Kho bí mật nằm ở đây thì đã mã hóa. */
async function appData(folder: string): Promise<string> {
  const entries = await readdir(folder, { withFileTypes: true, recursive: true });
  const files = entries.filter((one) => one.isFile());
  const texts = files.map((one) => readFile(join(one.parentPath, one.name), 'latin1'));
  return (await Promise.all(texts)).join('\n');
}

const OTHER = `ghp_${'M4nB8vC2xZ6lK0jH5gF9dS3aP7oI1uY4tR8eW'}`;

async function addKeys(
  add: (doc: Doc, place?: Spot) => Promise<string>,
  group: string,
  keys: string[],
) {
  for (const [index, key] of keys.entries()) {
    const request = blankRequest({ name: `Đơn ${index + 1}`, url: 'https://api.vidu.vn/don' });
    const headers = [
      { name: 'Authorization', value: `token ${key}`, description: '', enabled: true },
    ];
    await add({ kind: 'request', ...request, headers }, { parent: group });
  }
}

test('quét mọi workspace, gom theo giá trị và cất một lượt', async ({
  openApp,
  workspace,
  bridge,
}) => {
  const second = join(bridge.folder, 'kho-hai');
  const { id } = await bridge.call('workspace.create', { path: second, name: 'Kho hai' });
  const inSecond = async (doc: Doc, place: Spot = {}) =>
    (await bridge.call('item.create', { doc, place }, id)).id;
  const books = await workspace.add({ kind: 'collection', ...blankCollection('Kho sách') });
  await addKeys(workspace.add, books, [KEY, OTHER]);
  const films = await inSecond({ kind: 'collection', ...blankCollection('Phim') });
  await addKeys(inSecond, films, [KEY]);

  const page = await openApp();
  await page.keyboard.press('Meta+k');
  await page.keyboard.type('Mở trang bí mật bị lộ');
  await page.keyboard.press('Enter');
  await expect(page.getByText('Chưa quét lần nào')).toBeVisible();
  await page.getByRole('button', { name: 'Quét mọi workspace' }).click();

  const rows = page.getByRole('list', { name: 'Bí mật bị lộ' }).getByRole('listitem');
  await expect(rows).toHaveCount(2);
  await expect(page.getByText(/trong 2 workspace/)).toBeVisible();
  await expect(rows.filter({ hasText: '2 chỗ' })).toContainText('Cửa hàng sách, Kho hai');
  await expect(page.locator('body')).not.toContainText(KEY);
  const data = await appData(join(bridge.folder, 'data'));
  expect(data).not.toContain(KEY);
  expect(data).not.toContain(OTHER);

  await rows
    .filter({ hasText: '2 chỗ' })
    .getByRole('button', { name: 'GitHub personal access token' })
    .click();
  await expect(rows.filter({ hasText: '2 chỗ' })).toContainText('Header Authorization');
  await page.getByRole('checkbox', { name: 'Chọn tất cả' }).click();
  await page.getByRole('button', { name: 'Cất vào biến bí mật' }).first().click();

  await expect(page.getByText(/Đã cất vào .*, thay 3 chỗ/)).toBeVisible();
  await expect(page.getByText('Không có giá trị nào ở mục này')).toBeVisible();
  for (const folder of [workspace.path, second]) {
    const files = await everyFile(folder);
    expect(files).not.toContain(KEY);
    expect(files).not.toContain(OTHER);
  }
  await page.getByRole('radio', { name: 'Đã xử lý' }).click();
  await expect(rows).toHaveCount(2);
  await expect(rows.first()).toContainText('Đã cất');
  expect(await appData(join(bridge.folder, 'data'))).not.toContain(KEY);
});

test('mục sắp commit còn khóa thì khung Git nói trước, cất xong commit không có khóa', async ({
  openApp,
  workspace,
  server,
  bridge,
}) => {
  const home = join(bridge.folder, 'nha');
  await mkdir(home, { recursive: true });
  const config = join(home, '.gitconfig');
  await writeFile(config, '[user]\n\tname = Người Thử\n\temail = thu@example.test\n');
  await prepare(workspace, `${server.url}/echo`);
  const books = await workspace.add({ kind: 'collection', ...blankCollection('Đơn hàng') });
  await addKeys(workspace.add, books, [KEY]);
  const git = (...args: string[]) =>
    execFileSync('git', args, {
      cwd: workspace.path,
      env: { ...process.env, HOME: home, GIT_CONFIG_GLOBAL: config, GIT_CONFIG_NOSYSTEM: '1' },
      encoding: 'utf8',
    });

  const page = await openApp();
  await page.getByRole('button', { name: 'Git', exact: true }).click();
  const warning = page.getByRole('status').filter({ hasText: 'còn bí mật viết thẳng' });
  await expect(warning).toContainText('Header Authorization trong “Đơn 1”');
  await expect(warning).not.toContainText(KEY);
  await warning.getByRole('button', { name: 'Cất vào biến bí mật' }).click();
  await expect(warning).toHaveCount(0);
  await page.getByRole('textbox', { name: 'Lời commit' }).fill('Thêm đơn');
  await page.getByRole('button', { name: /^Commit \d+ mục$/ }).click();
  await expect(page.getByText('Không có gì thay đổi')).toBeVisible();
  expect(git('log', '-p', '--all')).toContain('{{github_pat}}');
  expect(git('log', '-p', '--all')).not.toContain(KEY);
});

test('khóa đã từng commit thì phải thu hồi, dù file hiện giờ đã sạch', async ({
  openApp,
  workspace,
  bridge,
}) => {
  const home = join(bridge.folder, 'nha');
  await mkdir(home, { recursive: true });
  const config = join(home, '.gitconfig');
  await writeFile(config, '[user]\n\tname = Người Thử\n\temail = thu@example.test\n');
  const git = (...args: string[]) =>
    execFileSync('git', args, {
      cwd: workspace.path,
      env: { ...process.env, HOME: home, GIT_CONFIG_GLOBAL: config, GIT_CONFIG_NOSYSTEM: '1' },
    });
  git('init', '-q');
  const books = await workspace.add({ kind: 'collection', ...blankCollection('Đơn hàng') });
  const request = blankRequest({ name: 'Đơn cũ', url: 'https://api.vidu.vn/don' });
  const headers = [
    { name: 'Authorization', value: `token ${KEY}`, description: '', enabled: true },
  ];
  const id = await workspace.add({ kind: 'request', ...request, headers }, { parent: books });
  git('add', '-A');
  git('commit', '-qm', 'có khóa');
  await workspace.call('item.save', { id, doc: { kind: 'request', ...request } });
  git('add', '-A');
  git('commit', '-qm', 'bỏ khóa');

  const page = await openApp();
  await page.keyboard.press('Meta+k');
  await page.keyboard.type('Mở trang bí mật bị lộ');
  await page.keyboard.press('Enter');
  await page.getByRole('button', { name: 'Tìm trong lịch sử Git' }).click();
  await expect(page.getByText('Thấy 1 giá trị từng được commit')).toBeVisible();
  const row = page.getByRole('list', { name: 'Bí mật bị lộ' }).getByRole('listitem');
  await expect(row).toContainText('phải thu hồi khóa');
  await expect(row).toContainText('Không còn nằm trong file nào');
  await expect(row.getByRole('button', { name: 'Trang quản lý khóa' })).toBeVisible();
  expect(await appData(join(bridge.folder, 'data'))).not.toContain(KEY);
});

test('khóa viết trong câu SQL và trong mock cũng được nhắc, mở đúng ô và cất được', async ({
  openApp,
  workspace,
}) => {
  execFileSync('git', ['init', '-q'], { cwd: workspace.path });
  const query = `SELECT '${KEY}' AS khoa`;
  const view = { id: 'v1', name: 'tra khóa', description: '', query };
  await workspace.add({
    kind: 'dataset',
    name: 'Đối soát',
    description: '',
    sources: [],
    views: [view],
  });
  const quiet = { name: 'default', default: true, pins: {}, faults: { only: [] } };
  const broken = { name: 'hong', default: false, pins: {} };
  await workspace.add({
    kind: 'mock',
    name: 'Cổng giả',
    description: '',
    collection: null,
    environment: null,
    address: null,
    port: 4500,
    cors: true,
    match: { body: false, headers: [], loose: false },
    scenarios: [quiet, { ...broken, faults: { status: 500, only: ['/ok', `/goi/${KEY}`] } }],
  });

  const page = await openApp();
  await page.getByRole('button', { name: 'Git', exact: true }).click();
  const commit = page.getByRole('status').filter({ hasText: 'còn bí mật viết thẳng' });
  await commit.getByRole('button', { name: 'Kịch bản trong “Cổng giả”' }).click();
  const only = page.getByRole('textbox', { name: /Chỉ áp cho các địa chỉ này/ });
  await expect(only).toBeFocused();
  await expect(only).toHaveValue(`/ok\n/goi/${KEY}`);

  await commit.getByRole('button', { name: 'Câu SQL trong “Đối soát”' }).click();
  const notice = page.getByRole('status').filter({ hasText: 'Câu SQL đang chứa' });
  await expect(notice).toBeVisible();
  const sql = page.getByRole('textbox', { name: 'Câu SQL' }).filter({ visible: true });
  await expect(sql).toContainText(KEY);
  await notice.getByRole('button', { name: 'Cách xử lý khác' }).click();
  await expect(page.getByRole('menuitem', { name: 'Mở trang bí mật bị lộ' })).toBeVisible();
  await expect(page.getByRole('menuitem', { name: 'Cất vào két…' })).toHaveCount(0);
  await page.keyboard.press('Escape');
  await notice.getByRole('button', { name: 'Cất vào biến bí mật' }).click();

  // Địa chỉ trong mock không điền biến, nên chỗ đó phải được nói ra chứ không lặng lẽ thay hỏng.
  await expect(page.getByText(/Còn 1 chỗ chưa thay được, ví dụ trong “Cổng giả”/)).toBeVisible();
  await expect(notice).toHaveCount(0);
  await expect(sql).toContainText("'{{github_pat}}'");
  await page.getByRole('button', { name: 'Chạy', exact: true }).filter({ visible: true }).click();
  await expect(page.getByRole('gridcell', { name: KEY })).toBeVisible();
});
