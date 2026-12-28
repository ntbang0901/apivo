import { execFile } from 'node:child_process';
import { readdir, readFile } from 'node:fs/promises';
import { join } from 'node:path';
import { expect, type TestWorkspace, test } from './app';
import { type Bridge, commandLine } from './bridge';

/** Chạy `s1post` trong workspace app đang mở, cùng kho dữ liệu với app. */
function s1post({ folder }: Bridge, { path }: TestWorkspace, args: string[], stdin = '') {
  // Server giả chạy cùng tiến trình với test, nên không được chờ dòng lệnh theo kiểu chặn.
  return new Promise<{ code: unknown; out: string; err: string }>((done) => {
    const child = execFile(
      commandLine,
      args,
      {
        cwd: path,
        env: { ...process.env, HOME: join(folder, 'nha'), S1POST_DATA: join(folder, 'data') },
      },
      (error, out, err) => done({ code: error?.code ?? 0, out, err }),
    );
    // Lệnh không đọc stdin có thể đã thoát trước khi ghi xong, không phải lỗi của nó.
    child.stdin?.on('error', () => {});
    child.stdin?.end(stdin);
  });
}

test('thứ tạo và sửa bằng dòng lệnh hiện ngay trong app, bí mật dùng chung một kho', async ({
  openApp,
  bridge,
  workspace,
  server,
}) => {
  const page = await openApp();
  const run = async (args: string[], stdin?: string) => {
    const ran = await s1post(bridge, workspace, args, stdin);
    expect(ran.code, ran.err).toBe(0);
    return ran;
  };
  await run(['collection', 'create', 'Kho sách', '--bearer', '{{token}}']);
  await run(['request', 'create', 'Kho sách', 'Danh sách 📚', '--url', `${server.url}/books`]);
  await run(['env', 'create', 'Máy chủ thử', 'trang=1']);
  await run(['env', 'set', 'Máy chủ thử', 'token', '--secret'], 'khoa-tu-terminal-91');

  await page.getByRole('treeitem', { name: /Kho sách/ }).click();
  await page.getByRole('treeitem', { name: /Danh sách/ }).dblclick();
  await page.getByRole('button', { name: /^Environment:/ }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Máy chủ thử', exact: true }).click();
  await page.getByRole('button', { name: 'Send', exact: true }).click();
  await expect(page.getByText('200 OK')).toBeVisible();
  expect(server.received.at(-1)?.headers.authorization).toBe('Bearer khoa-tu-terminal-91');

  // Request đang mở đổi theo file.
  await run(['request', 'update', 'Danh sách 📚', '--url', `${server.url}/books?tu=dong-lenh`]);
  await expect(page.getByRole('combobox', { name: 'URL' })).toContainText('tu=dong-lenh');

  // Gửi từ terminal lấy đúng môi trường đang chọn trong app.
  await expect.poll(async () => (await run(['send', 'Danh sách 📚'])).err).toContain('Máy chủ thử');
  expect(server.received.at(-1)?.path).toBe('/books?tu=dong-lenh');
  expect(server.received.at(-1)?.headers.authorization).toBe('Bearer khoa-tu-terminal-91');

  const files = (await readdir(workspace.path, { recursive: true })).filter((name) =>
    name.endsWith('.yaml'),
  );
  const texts = await Promise.all(
    files.map((name) => readFile(join(workspace.path, name), 'utf8')),
  );
  expect(texts.join('\n')).not.toContain('khoa-tu-terminal-91');
});

test('sửa bằng dòng lệnh lúc app chưa mở vẫn xem lại và đưa về được trong app', async ({
  openApp,
  bridge,
  workspace,
}) => {
  const run = async (args: string[]) => {
    const ran = await s1post(bridge, workspace, args);
    expect(ran.code, ran.err).toBe(0);
    return ran;
  };
  const url = 'http://127.0.0.1:9/don';
  await run(['collection', 'create', 'Kho sách']);
  await run(['request', 'create', 'Kho sách', 'Tạo đơn', '--url', url, '-d', 'bản một']);
  await run(['request', 'update', 'Tạo đơn', '-d', 'bản hai']);
  await run(['request', 'create', 'Kho sách', 'Nghe đơn', '--type', 'websocket', '--url', url]);

  const page = await openApp();
  await page.getByRole('treeitem', { name: /Kho sách/ }).click();
  await expect(page.getByRole('treeitem', { name: /Nghe đơn/ })).toContainText('WS');
  await page.getByRole('treeitem', { name: /Tạo đơn/ }).click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Change history' }).click();
  const versions = page.getByRole('complementary').getByRole('listitem');
  await expect(page.getByRole('button', { name: /Body: content changed/ })).toHaveCount(1);
  await versions.last().getByRole('button').first().click();
  const dialog = page.getByRole('dialog');
  await expect(dialog.getByRole('region', { name: 'Compare versions' })).toContainText('bản một');
  await dialog.getByRole('button', { name: 'Restore this version' }).click();
  await expect(page.getByText('Restored the old version')).toBeVisible();
  const file = join(workspace.path, 'collections/kho-sach/tao-don.yaml');
  await expect.poll(() => readFile(file, 'utf8')).toContain('bản một');
});
