import { execFile } from 'node:child_process';
import { join } from 'node:path';
import type { Locator, Page } from '@playwright/test';
import { blankCollection, blankFolder, blankRequest } from '../../src/state/blank';
import { expect, test } from './app';
import { commandLine } from './bridge';

const price = (value: number) => JSON.stringify({ ten: 'Số đỏ', gia: value });

const tab = (page: Page, list: string, name: RegExp) =>
  page.getByRole('tablist', { name: list }).getByRole('tab', { name });
const tree = (page: Page, name: RegExp) => page.getByRole('treeitem', { name });
const results = (page: Page) => page.getByRole('list').filter({ visible: true }).last();

async function send(page: Page, times: number, received: () => number) {
  await page.getByRole('button', { name: 'Gửi', exact: true }).click();
  await expect.poll(received).toBe(times);
}

/** Bấm phải vào chữ trong body response. */
const rightClickBody = (page: Page, text: string | RegExp): Promise<void> =>
  page.locator('.cm-content').filter({ visible: true }).last().getByText(text).click({
    button: 'right',
  });

test('kiểm tra một giá trị từ response, thấy đạt rồi thấy hỏng, và kiểm tra ở folder', async ({
  openApp,
  server,
  workspace,
}) => {
  server.files.set('/gia', price(45000));
  const collection = await workspace.add({ kind: 'collection', ...blankCollection('Kho') });
  const folder = await workspace.add(
    { kind: 'folder', ...blankFolder('Sách') },
    { parent: collection },
  );
  await workspace.add(
    { kind: 'request', ...blankRequest({ name: 'Xem giá', url: `${server.url}/gia` }) },
    { parent: folder },
  );
  const page = await openApp();
  await tree(page, /Kho/).click();
  await page.keyboard.press('ArrowRight');
  await tree(page, /Sách/).click();
  await page.keyboard.press('ArrowRight');

  // Kiểm tra đặt ở folder.
  await tree(page, /Sách/).dblclick();
  await tab(page, 'Các mục của folder', /Kiểm tra/).click();
  await page.getByRole('button', { name: 'Mã trạng thái 200' }).click();
  await page.keyboard.press('Meta+s');
  await expect
    .poll(async () => (await workspace.call('item.lineage', { id: folder }))[0]?.checks.length)
    .toBe(1);

  await tree(page, /Xem giá/).dblclick();
  const received = () => server.received.length;
  await send(page, 1, received);
  await rightClickBody(page, '45000');
  await page.getByRole('menuitem', { name: 'Kiểm tra giá trị này' }).click();
  await expect(page.getByText('Đã thêm 1 dòng vào bảng Kiểm tra')).toBeVisible();

  await tab(page, 'Các mục của request', /Kiểm tra/).click();
  await expect(page.getByRole('combobox', { name: 'Chỗ cần xem của dòng 1' })).toHaveValue('$.gia');
  await expect(page.getByRole('combobox', { name: 'Giá trị mong đợi của dòng 1' })).toHaveValue(
    '45000',
  );
  await expect(page.getByText('Còn 1 dòng kiểm tra từ “Sách”')).toBeVisible();

  await send(page, 2, received);
  await expect(page.getByRole('img', { name: 'Đạt' })).toBeVisible();
  await expect(tab(page, 'Các mục của response', /Kết quả test/)).toContainText('2/2');

  server.files.set('/gia', price(50000));
  await send(page, 3, received);
  await expect(page.getByRole('img', { name: 'Hỏng' })).toBeVisible();
  await expect(page.getByText('Lần gửi cuối: nhận được 50000')).toBeVisible();
  await tab(page, 'Các mục của response', /Kết quả test/).click();
  await expect(results(page)).toContainText('$.gia bằng 45000');
  await expect(results(page)).toContainText('nhận được 50000');
  await expect(page.getByRole('button', { name: 'Sách, bảng Kiểm tra' })).toBeVisible();

  // Đổi thành script vẫn đạt.
  server.files.set('/gia', price(45000));
  await page.getByRole('button', { name: 'Đổi thành script…' }).click();
  const dialog = page.getByRole('dialog', { name: 'Đổi thành script' });
  await expect(dialog.getByRole('checkbox', { name: '$.gia bằng 45000' })).toBeChecked();
  await dialog.getByRole('button', { name: 'Đổi thành script' }).click();
  const script = page.locator('.cm-content').filter({ visible: true }).first();
  await expect(script).toContainText('equals(json("$.gia"');
  await send(page, 4, received);
  await tab(page, 'Các mục của response', /Kết quả test/).click();
  await expect(tab(page, 'Các mục của response', /Kết quả test/)).toContainText('2/2');
});

test('tạo bộ kiểm tra từ response, sửa bằng bàn phím và lưu vào file', async ({
  openApp,
  server,
  workspace,
}) => {
  const collection = await workspace.add({ kind: 'collection', ...blankCollection('Kho') });
  const id = await workspace.add(
    { kind: 'request', ...blankRequest({ name: 'Sách', url: `${server.url}/books` }) },
    { parent: collection },
  );
  const page = await openApp();
  await tree(page, /Kho/).click();
  await page.keyboard.press('ArrowRight');
  await tree(page, /Sách/).dblclick();
  await send(page, 1, () => server.received.length);
  await page.getByRole('button', { name: 'Việc khác với response' }).click();
  await page.getByRole('menuitem', { name: 'Tạo kiểm tra từ response' }).click();
  const rows = page.getByRole('list', { name: 'Các dòng kiểm tra' }).getByRole('listitem');
  await expect(rows).toHaveCount(5);
  await page.getByRole('button', { name: 'Xóa dòng 2' }).click();
  await expect(rows).toHaveCount(4);

  await page.getByRole('button', { name: 'Thêm kiểm tra', exact: true }).click();
  const value: Locator = page.getByRole('combobox', { name: 'Giá trị mong đợi của dòng 5' });
  await expect(value).toBeFocused();
  await page.keyboard.press('Meta+a');
  await page.keyboard.type('201');
  await page.keyboard.press('Meta+Enter');
  await expect.poll(() => server.received.length).toBe(2);
  await expect(page.getByText('Lần gửi cuối: nhận được 200')).toBeVisible();

  await page.keyboard.press('Meta+s');
  await expect
    .poll(async () => {
      const { doc } = await workspace.call('item.read', { id });
      return doc.kind === 'request' ? doc.checks.map((row) => `${row.check} ${row.value}`) : [];
    })
    .toEqual(['status 200', 'header application/json', 'json integer', 'json array', 'status 201']);
});

test('dòng có tên bị che vẫn hiện kết quả, và script lỗi thì bảng nói vì sao chưa chạy', async ({
  openApp,
  server,
  workspace,
}) => {
  server.files.set('/gia', price(45000));
  const collection = await workspace.add({ kind: 'collection', ...blankCollection('Kho') });
  // Chữ giống mật khẩu nằm trong tên test nên tên đó bị che trong kết quả.
  const secret = 'password=hunter2-rat-kin';
  const row = {
    check: 'body',
    path: '',
    is: 'notContains',
    value: secret,
    name: '',
    enabled: true,
  };
  await workspace.add(
    {
      kind: 'request',
      ...blankRequest({ name: 'Xem giá', url: `${server.url}/gia` }),
      checks: [row],
    },
    { parent: collection },
  );
  const page = await openApp();
  await tree(page, /Kho/).click();
  await page.keyboard.press('ArrowRight');
  await tree(page, /Xem giá/).dblclick();
  const received = () => server.received.length;
  await send(page, 1, received);
  await tab(page, 'Các mục của request', /Kiểm tra/).click();
  await expect(page.getByRole('img', { name: 'Đạt' })).toBeVisible();

  await tab(page, 'Các mục của request', /Scripts/).click();
  await tab(page, 'Lúc chạy script', /Sau khi nhận/).click();
  await page.locator('.cm-content').filter({ visible: true }).first().click();
  await page.keyboard.insertText("throw new Error('hỏng rồi');");
  await send(page, 2, received);
  await tab(page, 'Các mục của request', /Kiểm tra/).click();
  await expect(
    page.getByText('Lần gửi cuối chưa chạy tới dòng này vì script sau khi nhận bị lỗi'),
  ).toBeVisible();
  await expect(page.getByRole('img', { name: 'Đạt' })).toHaveCount(0);
});

test('dòng lệnh và lần chạy collection dùng cùng bảng kiểm tra, kết quả chạy hiện được trang hiển thị', async ({
  openApp,
  server,
  workspace,
  bridge,
}) => {
  server.files.set('/gia', price(45000));
  const collection = await workspace.add({ kind: 'collection', ...blankCollection('Kho') });
  const row = { check: 'json', path: '$.gia', is: 'equals', value: '1', name: '', enabled: true };
  await workspace.add(
    {
      kind: 'request',
      ...blankRequest({ name: 'Xem giá', url: `${server.url}/gia` }),
      checks: [row],
      scripts: {
        beforeRequest: '',
        afterResponse: "pm.visualizer.set('<h1>{{ten}}</h1>', pm.response.json());",
      },
    },
    { parent: collection },
  );

  // Server giả chạy cùng tiến trình với test, nên không được chờ dòng lệnh theo kiểu chặn.
  const printed = await new Promise<{ code: unknown; stdout: string }>((done) => {
    execFile(
      commandLine,
      ['run', workspace.path],
      { env: { ...process.env, HOME: join(bridge.folder, 'nha') } },
      (error, stdout) => done({ code: error?.code ?? 0, stdout }),
    );
  });
  expect(printed.stdout).toContain('$.gia bằng 1');
  expect(printed.stdout).toContain('nhận được 45000');
  expect(printed.code).toBe(1);

  const page = await openApp();
  await tree(page, /Kho/).click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Chạy…' }).click();
  await page.getByRole('button', { name: 'Chạy 1 request' }).filter({ visible: true }).click();
  await page.getByRole('option', { name: /Xem giá/ }).click();
  const detail = page.getByRole('region', { name: 'Chi tiết dòng đang chọn' });
  await detail.getByRole('tab', { name: /Kết quả test/ }).click();
  await expect(detail).toContainText('$.gia bằng 1');
  await expect(detail).toContainText('nhận được 45000');
  await detail.getByRole('tab', { name: /Hiển thị/ }).click();
  await expect(
    detail.locator('iframe[title="Trang hiển thị"]').contentFrame().getByRole('heading'),
  ).toHaveText('Số đỏ');
});

test('request theo bản gốc nói bảng Kiểm tra lấy của ai trước khi sửa', async ({
  openApp,
  server,
  workspace,
}) => {
  const collection = await workspace.add({ kind: 'collection', ...blankCollection('Kho') });
  const row = { check: 'status', path: '', is: 'equals', value: '200', name: '', enabled: true };
  const source = blankRequest({ name: 'Bản gốc', url: `${server.url}/books` });
  const origin = await workspace.add(
    { kind: 'request', ...source, checks: [row] },
    { parent: collection },
  );
  await workspace.add(
    { kind: 'request', ...source, checks: [row], name: 'Bản theo', link: { to: origin, own: [] } },
    { parent: collection },
  );
  const page = await openApp();
  await tree(page, /Kho/).click();
  await page.keyboard.press('ArrowRight');
  await tree(page, /Bản theo/).dblclick();
  await tab(page, 'Các mục của request', /Kiểm tra/).click();
  const rows = page.getByRole('list', { name: 'Các dòng kiểm tra' }).getByRole('listitem');
  await expect(rows).toHaveCount(1);
  await expect(page.getByRole('button', { name: 'Sửa riêng ở đây' })).toBeVisible();

  await page.getByRole('button', { name: 'Dưới 500 ms' }).click();
  await expect(rows).toHaveCount(2);
  await expect(page.getByText('Scripts và Kiểm tra đang theo “Bản gốc”. Sửa ở đâu?')).toBeVisible();
  await page.getByRole('button', { name: 'Sửa riêng ở đây' }).click();
  await expect(page.getByText('Viết riêng ở đây, không theo “Bản gốc”')).toBeVisible();
  await page.getByRole('button', { name: 'Dùng lại bản gốc' }).click();
  await expect(rows).toHaveCount(1);
});
