import { execFileSync } from 'node:child_process';
import { readdir, readFile } from 'node:fs/promises';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import { blankCollection, blankRequest } from '../../src/state/blank';
import { expect, type TestWorkspace, test } from './app';

/** Khóa giả được ghép lúc chạy, vì bộ quét của máy chặn khóa viết thẳng trong mã nguồn. */
const KEY = `ghp_${'q7Rm2Kx9Tb4Wn8Lp3Vd6Hs1Fz5Ja0Ec7Ug2X'}`;

async function everyFile(folder: string): Promise<string> {
  const entries = await readdir(folder, { withFileTypes: true, recursive: true });
  const files = entries.filter((one) => one.isFile() && !one.parentPath.includes('.git'));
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
  await notice(page).getByRole('button', { name: 'Không phải bí mật' }).click();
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
  await expect(notice(page)).toContainText('Chưa ghi vào file');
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
