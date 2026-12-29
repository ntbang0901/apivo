import { execFile } from 'node:child_process';
import { readdir, readFile } from 'node:fs/promises';
import { join } from 'node:path';
import { expect, type TestWorkspace, test } from './app';
import { type Bridge, commandLine } from './bridge';

/** Runs `s1post` in the workspace the app has open, sharing the app's data store. */
function s1post({ folder }: Bridge, { path }: TestWorkspace, args: string[], stdin = '') {
  // The fake server runs in the test process, so the command line must not be awaited blocking.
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
    // A command not reading stdin may exit before the write finishes, not its fault.
    child.stdin?.on('error', () => {});
    child.stdin?.end(stdin);
  });
}

test('what is created and edited from the command line shows in the app at once, secrets sharing one store', async ({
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

  // The open request follows the file.
  await run(['request', 'update', 'Danh sách 📚', '--url', `${server.url}/books?tu=dong-lenh`]);
  await expect(page.getByRole('combobox', { name: 'URL' })).toContainText('tu=dong-lenh');

  // Sending from the terminal uses the environment selected in the app.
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

test('edits from the command line while the app was closed can be reviewed and reverted in the app', async ({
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
