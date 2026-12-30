import { readFile, writeFile } from 'node:fs/promises';
import { createServer } from 'node:http';
import type { AddressInfo } from 'node:net';
import { join } from 'node:path';
import { blankCollection, blankRequest } from '../../src/state/blank';
import { expect, test } from './app';

// Every other spec runs in English. This one holds the Vietnamese interface together.
test.use({ language: 'vi', locale: 'vi-VN' });

test('the interface reads Vietnamese, keeps technical terms and translates engine errors', async ({
  workspace,
  openApp,
  server,
}) => {
  const parent = await workspace.add({ kind: 'collection', ...blankCollection('Cửa hàng') });
  const add = (name: string, url: string) =>
    workspace.add({ kind: 'request', ...blankRequest({ name, url }) }, { parent });
  await add('Danh sách sách', `${server.url}/books`);
  await add('Gọi vào chỗ trống', 'http://127.0.0.1:1/');
  await add('Thiếu variable', `${server.url}/books?q={{chưa có}}`);
  const page = await openApp();

  await page.getByRole('treeitem', { name: /Cửa hàng/ }).click();
  await page.getByRole('treeitem', { name: /Danh sách sách/ }).dblclick();
  await page.getByRole('button', { name: 'Gửi', exact: true }).click();
  await expect(page.getByRole('tab', { name: /^Headers/ }).last()).toBeVisible();
  await expect(page.getByRole('contentinfo')).toContainText('Globals');
  await expect.poll(() => server.received.map(({ path }) => path)).toContain('/books');

  await page.getByRole('treeitem', { name: /Gọi vào chỗ trống/ }).dblclick();
  await page.getByRole('button', { name: 'Gửi', exact: true }).click();
  await expect(page.getByText(/Không kết nối được tới 127\.0\.0\.1:1/)).toBeVisible();
  await expect(page.getByText(/could not connect/i)).toHaveCount(0);

  await page.getByRole('treeitem', { name: /Thiếu variable/ }).dblclick();
  await page.getByRole('button', { name: 'Gửi', exact: true }).click();
  await expect(page.getByText('Variable chưa khai báo: chưa có').first()).toBeVisible();
});

test('reasons that travel with the data are translated too, not only thrown errors', async ({
  workspace,
  openApp,
}) => {
  const server = createServer((_, response) => {
    response.writeHead(200, { 'content-length': '50', 'set-cookie': '__Host-a=1' });
    response.write('half');
    setTimeout(() => response.destroy(), 100);
  });
  await new Promise<void>((done) => server.listen(0, '127.0.0.1', done));
  const { port } = server.address() as AddressInfo;
  const parent = await workspace.add({ kind: 'collection', ...blankCollection('Kho') });
  await workspace.add(
    { kind: 'request', ...blankRequest({ name: 'half', url: `http://127.0.0.1:${port}/` }) },
    { parent },
  );
  const page = await openApp();
  await page.getByRole('treeitem', { name: /Kho/ }).click();
  await page.getByRole('treeitem', { name: /half/ }).dblclick();
  await page.getByRole('button', { name: 'Gửi', exact: true }).click();
  await expect(
    page.getByText('Chỉ nhận được 4 B rồi dừng: server đóng kết nối trước khi gửi xong response'),
  ).toBeVisible();
  await page
    .getByRole('tab', { name: /^Cookies/ })
    .last()
    .click();
  await expect(page.getByText(/Không được nhận: tên bắt đầu bằng __Host- cần có/)).toBeVisible();
  await new Promise((done) => server.close(done));

  const file = join(workspace.path, 'collections/kho/half.yaml');
  await writeFile(file, `${await readFile(file, 'utf8')}note: "open\n`);
  await expect(page.getByText(/^Có dấu nháy chưa đóng \(dòng \d+, cột \d+\)$/)).toBeVisible();
});
