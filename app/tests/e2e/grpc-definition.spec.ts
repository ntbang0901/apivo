import { copyFile, mkdir, readFile, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import { expect, test } from './app';
import { chooseMethod, code, methodBox, openSaved, pickPath, tab } from './grpcPage';
import { startGrpc } from './grpcServer';
import { startSelfSigned } from './secure';

const PROTO = join(import.meta.dirname, '../../../crates/testkit/grpc');
const FILES = ['api/shop.proto', 'api/shared/money.proto', 'vendor/common/page.proto'];
const OUTSIDE_HINT = 'other machines do not have this file';

/** Chép bộ file mẫu ra một thư mục nằm ngoài workspace. */
async function protos(folder: string): Promise<string> {
  const source = join(folder, 'protos');
  for (const file of FILES) {
    await mkdir(join(source, file, '..'), { recursive: true });
    await copyFile(join(PROTO, file), join(source, file));
  }
  return source;
}

const definition = (page: Page) => page.getByRole('region', { name: 'Protobuf definition' });
const listed = (page: Page, name: 'Definition files' | 'Import paths') =>
  definition(page).getByRole('list', { name }).getByRole('listitem');

async function openDefinition(page: Page): Promise<void> {
  await tab(page, /^Definition/).click();
  await definition(page).getByRole('combobox', { name: 'Get the definition from' }).click();
  await page.getByRole('option', { name: '.proto files' }).click();
}

async function add(page: Page, button: string, path: string, how: string): Promise<void> {
  await definition(page).getByRole('button', { name: button }).click();
  await pickPath(page, path);
  const outside = page.getByRole('dialog', { name: 'Files are outside the workspace' });
  await outside.getByRole('button', { name: how }).click();
}

test('dùng thư mục tại chỗ, rồi đặt cho cả collection và hoàn tác', async ({
  openApp,
  workspace,
  bridge,
}) => {
  const server = await startGrpc({ reflection: false });
  const source = await protos(bridge.folder);
  const url = server.host;
  const page = await openSaved({ workspace, openApp }, { name: 'Tại chỗ', url });
  await openDefinition(page);
  await add(page, 'Add folder…', join(source, 'api'), 'Use in place');
  await add(page, 'Add import folder…', join(source, 'vendor'), 'Use in place');
  await expect(listed(page, 'Definition files')).toContainText([OUTSIDE_HINT]);
  await expect(listed(page, 'Import paths')).toHaveCount(2);
  await chooseMethod(page, 'Echo');
  await tab(page, /^Message/).click();
  await page.keyboard.press('Meta+Enter');
  await code(page, '0 OK');

  await tab(page, /^Definition/).click();
  await definition(page).getByRole('button', { name: 'Remove' }).first().waitFor();
  await page.getByRole('button', { name: 'Use for the whole collection' }).click();
  await expect(definition(page)).toContainText('Use the files of Cửa hàng');
  await page.getByRole('button', { name: 'Undo' }).click();
  await expect(listed(page, 'Definition files')).toHaveCount(1);
  server.stop();
});

test('chép đè file đã sửa thì hỏi trước, thôi thì giữ nguyên bản đang có', async ({
  openApp,
  workspace,
  bridge,
}) => {
  const source = await protos(bridge.folder);
  const file = join(source, 'api/shop.proto');
  const page = await openSaved({ workspace, openApp }, { name: 'Chép đè', url: '127.0.0.1:1' });
  await openDefinition(page);
  await add(page, 'Add file…', file, 'Copy into workspace');
  await expect(listed(page, 'Definition files')).toHaveCount(1);
  const [kept] = await listed(page, 'Definition files').allInnerTexts();
  const copy = join(workspace.path, String(kept).trim());
  const before = await readFile(copy, 'utf8');

  await writeFile(file, before.replace('rpc Echo(Order)', 'rpc Repeat(Order)'));
  const conflicts = page.getByRole('dialog', { name: 'Overwrite 1 file in the workspace?' });
  await add(page, 'Add file…', file, 'Copy into workspace');
  await conflicts.getByRole('button', { name: 'Cancel', exact: true }).click();
  await expect(conflicts).toHaveCount(0);
  expect(await readFile(copy, 'utf8')).toBe(before);

  await add(page, 'Add file…', file, 'Copy into workspace');
  await conflicts.getByRole('button', { name: 'Overwrite' }).click();
  await expect.poll(() => readFile(copy, 'utf8')).toContain('rpc Repeat(Order)');
});

test('kéo file .proto vào thì chép vào workspace', async ({ openApp, workspace }) => {
  const page = await openSaved({ workspace, openApp }, { name: 'Kéo thả', url: '127.0.0.1:1' });
  await openDefinition(page);
  const data = await page.evaluateHandle(() => {
    const transfer = new DataTransfer();
    const text = 'syntax = "proto3"; message A {} service Kho { rpc Lay(A) returns (A); }';
    transfer.items.add(new File([text], 'kho.proto'));
    return transfer;
  });
  await definition(page).dispatchEvent('drop', { dataTransfer: data });
  await expect(listed(page, 'Definition files')).toContainText(['kho.proto']);
  await methodBox(page).click();
  await expect(page.getByRole('option', { name: /^Lay/ })).toBeVisible();
});

/** Nơi đăng file định nghĩa, các file nó import nằm cùng chỗ. */
async function publish(folder: string) {
  const paths = new Map(FILES.map((file) => [`/${file.replace('vendor/', 'api/')}`, file]));
  return startSelfSigned(folder, {
    answer: (request, response) => {
      const file = paths.get(request.url ?? '');
      if (!file) return void response.writeHead(404).end();
      void readFile(join(PROTO, file)).then((content) => response.writeHead(200).end(content));
    },
  });
}

test('thêm link https: chứng chỉ lạ thì báo lỗi, tin CA rồi tải lại thì có method', async ({
  openApp,
  workspace,
  bridge,
}) => {
  const host = await publish(bridge.folder);
  const page = await openSaved({ workspace, openApp }, { name: 'Từ link', url: '127.0.0.1:1' });
  await openDefinition(page);
  await definition(page).getByRole('button', { name: 'Add link…' }).click();
  const asked = page.getByRole('dialog', { name: 'Add a link to a definition file' });
  await asked.getByRole('textbox').fill(`${host.url}/api/shop.proto`);
  await page.keyboard.press('Enter');
  const problems = definition(page).getByRole('list', { name: 'Problems in the definition' });
  await expect(problems).toContainText(/certificate/i);

  const settings = await workspace.call('settings.get');
  await workspace.call('settings.set', { settings: { ...settings, caFiles: [host.cert] } });
  await page.getByRole('button', { name: 'Reload definition' }).click();
  await expect(problems).toHaveCount(0);
  await methodBox(page).click();
  await expect(page.getByRole('option', { name: /^Echo/ })).toBeVisible();
  host.stop();
});
