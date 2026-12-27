import { readFile } from 'node:fs/promises';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import type { ExampleDoc } from '../../src/engine/api';
import { blankBody, blankCollection, blankFolder, blankRequest } from '../../src/state/blank';
import { expect, type TestWorkspace, test } from './app';
import type { Bridge } from './bridge';

const SECRET = 'khoa-that-cua-cua-hang';

async function fillShop({ add, call }: TestWorkspace, server: string): Promise<string> {
  const collection = await add({
    kind: 'collection',
    ...blankCollection('Cửa hàng 😀'),
    variables: [
      { name: 'host', value: server, description: '', secret: false, enabled: true },
      { name: 'khoa', value: null, description: '', secret: true, enabled: true },
    ],
  });
  const folder = await add({ kind: 'folder', ...blankFolder('Đơn') }, { parent: collection });
  await add(
    {
      kind: 'request',
      ...blankRequest({
        name: 'Xem đơn',
        url: '{{host}}/echo',
        headers: [{ name: 'X-Khoa', value: '{{khoa}}', description: '', enabled: true }],
        scripts: {
          beforeRequest: '',
          afterResponse: "pm.test('Trả về 200', () => pm.response.to.have.status(200));",
        },
      }),
    },
    { parent: folder },
  );
  await call('variables.set', { scope: collection, name: 'khoa', value: SECRET, secret: true });
  return collection;
}

const tree = (page: Page, name: string | RegExp) => page.getByRole('treeitem', { name });

/** Trả lời hộp hỏi đường dẫn, thứ thay cho hộp lưu file khi app chạy trong trình duyệt. */
async function givePath(page: Page, path: string): Promise<void> {
  const field = page.getByRole('textbox', { name: 'Đường dẫn đầy đủ' });
  await field.fill(path);
  await field.press('Enter');
}

async function exportFromTree(page: Page, name: RegExp): Promise<void> {
  await tree(page, name).first().click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Xuất…' }).click();
}

const target = (bridge: Bridge, name: string) => join(bridge.folder, name);

async function importFile(page: Page, path: string): Promise<void> {
  await page.keyboard.press('Meta+o');
  await page.getByRole('button', { name: 'Chọn file', exact: true }).click();
  await givePath(page, path);
}

test('xuất collection sau hai lần bấm, không kèm bí mật, nhập lại thành bản sao và gửi được', async ({
  openApp,
  workspace,
  bridge,
  server,
}) => {
  await fillShop(workspace, server.url);
  const page = await openApp();
  await exportFromTree(page, /Cửa hàng/);

  const dialog = page.getByRole('dialog', { name: 'Xuất “Cửa hàng 😀”' });
  await expect(dialog.getByText('1 giá trị bí mật không nằm trong file: khoa.')).toBeVisible();
  await expect(dialog.getByText('Cửa hàng 😀.postman_collection.json')).toBeVisible();
  const file = target(bridge, 'cua-hang.json');
  await dialog.getByRole('button', { name: 'Xuất', exact: true }).click();
  await givePath(page, file);
  await expect(page.getByText('Đã xuất')).toBeVisible();
  await expect(dialog).toBeHidden();
  const written = await readFile(file, 'utf8');
  expect(written).toContain('{{host}}/echo');
  expect(written).not.toContain(SECRET);

  await importFile(page, file);
  await page.getByRole('radio', { name: 'Tạo bản sao', exact: true }).check();
  await page.getByRole('button', { name: 'Nhập 1 collection' }).click();
  await expect(tree(page, /Cửa hàng/)).toHaveCount(2);
  // Chỉ mở bản sao, để request gửi đi chắc chắn là của bản vừa nhập.
  await tree(page, /Cửa hàng 😀 \(/).press('ArrowRight');
  await tree(page, /^Đơn/).press('ArrowRight');
  await tree(page, /Xem đơn/).dblclick();
  await page.getByRole('button', { name: 'Gửi', exact: true }).click();
  await expect(page.getByText('200 OK')).toBeVisible();
  expect(server.received.at(-1)?.path).toBe('/echo');
});

test('bật ghi cả giá trị bí mật thì nút đổi chữ và file có giá trị', async ({
  openApp,
  workspace,
  bridge,
  server,
}) => {
  await fillShop(workspace, server.url);
  const page = await openApp();
  await exportFromTree(page, /Cửa hàng/);
  const dialog = page.getByRole('dialog', { name: 'Xuất “Cửa hàng 😀”' });
  await dialog.getByRole('checkbox', { name: 'Ghi cả giá trị bí mật' }).check();
  await expect(dialog.getByText('Ai có file là dùng được.')).toBeVisible();
  await dialog.getByRole('button', { name: 'Xuất kèm bí mật' }).click();
  const file = target(bridge, 'co-bi-mat.json');
  await givePath(page, file);
  await expect(page.getByText('Đã xuất')).toBeVisible();
  expect(await readFile(file, 'utf8')).toContain(SECRET);
});

test('xuất toàn bộ dữ liệu từ Cài đặt rồi nhập vào workspace mới thì đủ số phần tử', async ({
  openApp,
  workspace,
  bridge,
  server,
}) => {
  await fillShop(workspace, server.url);
  await workspace.add({
    kind: 'environment',
    name: 'Thử',
    description: '',
    color: '',
    careful: false,
    confirmChanges: false,
    extends: null,
    variables: [{ name: 'a', value: '1', description: '', secret: false, enabled: true }],
  });
  const page = await openApp();
  await page.keyboard.press('Meta+Comma');
  await page.getByTestId('editor').getByRole('button', { name: 'Dữ liệu', exact: true }).click();

  for (const [button, name] of [
    ['Sao lưu…', 'sao-luu.zip'],
    ['Xuất…', 'dump.zip'],
  ] as const) {
    await page.getByRole('button', { name: button, exact: true }).click();
    const dialog = page.getByRole('dialog', { name: 'Xuất toàn bộ dữ liệu' });
    await dialog.getByRole('button', { name: 'Xuất', exact: true }).click();
    await givePath(page, target(bridge, name));
    await expect(dialog).toBeHidden();
    await expectSameCounts(bridge, target(bridge, name), name);
  }
});

test('xuất file .http rồi nhập lại, gửi được', async ({ openApp, workspace, bridge, server }) => {
  const formats = await workspace.call('import.formats');
  test.skip(!formats.some(({ id }) => id === 'http-file'), 'app chưa có phần đọc file .http');
  await fillShop(workspace, server.url);
  const page = await openApp();
  await exportFromTree(page, /Cửa hàng/);
  const dialog = page.getByRole('dialog', { name: 'Xuất “Cửa hàng 😀”' });
  await dialog.getByRole('combobox', { name: 'Định dạng' }).click();
  await page.getByRole('option', { name: 'File .http' }).click();
  await dialog.getByRole('radio', { name: 'Các file trong một thư mục' }).click();
  const folder = target(bridge, 'http');
  await dialog.getByRole('button', { name: 'Xuất', exact: true }).click();
  await givePath(page, folder);
  await expect(dialog).toBeHidden();

  await importFile(page, join(folder, 'Cửa hàng 😀.http'));
  await page.getByRole('button', { name: /^Nhập 1 collection/ }).click();
  await tree(page, /^Cửa hàng 😀$/)
    .last()
    .press('ArrowRight');
  await tree(page, /Xem đơn/)
    .last()
    .dblclick();
  await page.getByRole('button', { name: 'Gửi', exact: true }).click();
  await expect(page.getByText('200 OK')).toBeVisible();
  expect(server.received.at(-1)?.path).toBe('/echo');
});

test('đổi định dạng thì danh sách file đổi theo, một file chữ thì sao chép được', async ({
  openApp,
  workspace,
  server,
}) => {
  await fillShop(workspace, server.url);
  const page = await openApp();
  await exportFromTree(page, /Cửa hàng/);
  const dialog = page.getByRole('dialog', { name: 'Xuất “Cửa hàng 😀”' });
  await expect(dialog.getByRole('button', { name: 'Sao chép' })).toBeVisible();
  await dialog.getByRole('combobox', { name: 'Định dạng' }).click();
  await page.getByRole('option', { name: 'File .http' }).click();
  await expect(dialog.getByText('Cửa hàng 😀.http')).toBeVisible();
  await expect(dialog.getByText('http-client.private.env.json')).toBeVisible();
  await expect(dialog.getByRole('button', { name: 'Sao chép' })).toBeHidden();
});

test('xuất được mà không chạm chuột', async ({ openApp, workspace, bridge, server }) => {
  await fillShop(workspace, server.url);
  const page = await openApp();
  await tree(page, /Cửa hàng/).dblclick();
  await page.keyboard.press('ControlOrMeta+Shift+P');
  await page.getByRole('dialog', { name: 'Tìm nhanh' }).getByRole('combobox').fill('> Xuất…');
  await page.keyboard.press('Enter');
  const dialog = page.getByRole('dialog', { name: 'Xuất “Cửa hàng 😀”' });
  await expect(dialog.getByRole('button', { name: 'Xuất', exact: true })).toBeFocused();
  await page.keyboard.press('Enter');
  const file = target(bridge, 'ban-phim.json');
  await givePath(page, file);
  await expect(dialog).toBeHidden();
  expect(await readFile(file, 'utf8')).toContain('{{host}}/echo');
});

test('chỗ viết thẳng mật khẩu nằm trong ví dụ thì dẫn tới đúng ví dụ đó', async ({
  openApp,
  workspace,
}) => {
  const collection = await workspace.add({ kind: 'collection', ...blankCollection('Kho') });
  const header = {
    name: 'X-Api-Key',
    value: 'mat-khau-trong-vi-du',
    description: '',
    enabled: true,
  };
  const example: ExampleDoc = {
    id: 'vd',
    name: 'Khi có khóa',
    baseline: false,
    rules: { ignored: [], anyOrder: false, key: '', keyOrder: false },
    request: {
      method: 'GET',
      url: 'http://a.test',
      params: [],
      pathParams: [],
      headers: [header],
      body: blankBody(),
    },
    response: {
      status: 200,
      reason: '',
      headers: [],
      body: '',
      base64: false,
      cut: false,
      language: 'json',
    },
  };
  await workspace.add(
    { kind: 'request', ...blankRequest({ name: 'Xem kho', examples: [example] }) },
    { parent: collection },
  );
  const page = await openApp();
  await exportFromTree(page, /^Kho/);
  const plain = page.getByRole('region', { name: 'Bí mật viết thẳng' });
  await expect(plain.getByRole('listitem')).toHaveCount(1);
  await plain.getByRole('button', { name: 'Tới chỗ đó' }).click();
  await expect(page.getByRole('tab', { name: /Khi có khóa/, selected: true })).toBeVisible();
});

test('chọn nhiều collection rồi xuất một lần thì mỗi collection một file', async ({
  openApp,
  workspace,
  server,
}) => {
  await fillShop(workspace, server.url);
  await workspace.add({ kind: 'collection', ...blankCollection('Kho') });
  const page = await openApp();
  await tree(page, /^Kho/).click();
  await tree(page, /Cửa hàng/).click({ modifiers: ['Meta'] });
  await exportFromTree(page, /Cửa hàng/);
  const dialog = page.getByRole('dialog', { name: 'Xuất 2 mục' });
  await expect(dialog.getByText('Kho.postman_collection.json')).toBeVisible();
  await expect(dialog.getByText('Cửa hàng 😀.postman_collection.json')).toBeVisible();
});

test('xuất một môi trường từ menu của nó, giá trị bí mật ở lại máy', async ({
  openApp,
  workspace,
  bridge,
}) => {
  const environment = await workspace.add({
    kind: 'environment',
    name: 'Máy thật',
    description: '',
    color: '',
    careful: false,
    confirmChanges: false,
    extends: null,
    variables: [
      { name: 'host', value: 'http://a.vn', description: '', secret: false, enabled: true },
      { name: 'khoa', value: null, description: '', secret: true, enabled: true },
    ],
  });
  await workspace.call('variables.set', {
    scope: environment,
    name: 'khoa',
    value: SECRET,
    secret: true,
  });
  const page = await openApp();
  await page.getByRole('navigation').getByRole('button', { name: 'Môi trường' }).click();
  await page.getByRole('button', { name: 'Máy thật', exact: true }).first().click({
    button: 'right',
  });
  await page.getByRole('menuitem', { name: 'Xuất…' }).click();
  const dialog = page.getByRole('dialog', { name: 'Xuất “Máy thật”' });
  await expect(dialog.getByText('Máy thật.postman_environment.json')).toBeVisible();
  const file = target(bridge, 'moi-truong.json');
  await dialog.getByRole('button', { name: 'Xuất', exact: true }).click();
  await givePath(page, file);
  await expect(dialog).toBeHidden();
  const written = JSON.parse(await readFile(file, 'utf8'));
  expect(written.values).toEqual([
    expect.objectContaining({ key: 'host', value: 'http://a.vn' }),
    expect.objectContaining({ key: 'khoa', value: '', type: 'secret' }),
  ]);
});

test('xuất biến toàn cục từ menu rồi kéo file vào workspace khác để nhập lại', async ({
  openApp,
  workspace,
  bridge,
}) => {
  const { doc } = await workspace.call('item.read', { id: 'globals' });
  if (doc.kind !== 'environment') throw new Error('biến toàn cục phải có dạng môi trường');
  const variables = [
    { name: 'vung', value: 'miền bắc 😀', description: '', secret: false, enabled: true },
    { name: 'khoa', value: null, description: '', secret: true, enabled: true },
  ];
  await workspace.call('item.save', { id: 'globals', doc: { ...doc, variables } });
  await workspace.call('variables.set', {
    scope: 'globals',
    name: 'khoa',
    value: SECRET,
    secret: true,
  });
  const page = await openApp();
  await page.getByRole('navigation').getByRole('button', { name: 'Môi trường' }).click();
  await page.getByRole('button', { name: 'Biến toàn cục', exact: true }).first().click({
    button: 'right',
  });
  await page.getByRole('menuitem', { name: 'Xuất…' }).click();
  const dialog = page.getByRole('dialog', { name: 'Xuất “Biến toàn cục”' });
  await expect(dialog.getByText('Cửa hàng sách.postman_globals.json')).toBeVisible();
  const file = target(bridge, 'toan-cuc.json');
  await dialog.getByRole('button', { name: 'Xuất', exact: true }).click();
  await givePath(page, file);
  await expect(dialog).toBeHidden();
  const written = await readFile(file, 'utf8');
  expect(written).not.toContain(SECRET);

  const path = join(bridge.folder, 'noi-khac');
  const { id } = await bridge.call('workspace.create', { path, name: 'Nơi khác' });
  // Đường dẫn mở cửa sổ mới cho một workspace, như khi mở thêm cửa sổ.
  await page.goto('about:blank');
  await page.goto(`${bridge.url}&workspace=${encodeURIComponent(path)}`);
  await expect(page.getByRole('button', { name: /Nơi khác/ }).first()).toBeVisible();
  await dropFile(page, 'toan-cuc.postman_globals.json', written);
  await page.getByRole('button', { name: /^Nhập/ }).click();
  await expect
    .poll(async () => JSON.stringify(await bridge.call('item.read', { id: 'globals' }, id)))
    .toContain('miền bắc 😀');
});

async function dropFile(page: Page, name: string, content: string): Promise<void> {
  const data = await page.evaluateHandle(
    (file) => {
      const transfer = new DataTransfer();
      transfer.items.add(new File([file.content], file.name));
      return transfer;
    },
    { name, content },
  );
  const place = page.locator('[role="tabpanel"], [role="tablist"]').first();
  await place.dispatchEvent('dragover', { dataTransfer: data });
  await expect(page.getByText('Thả vào đây để nhập')).toBeVisible();
  await place.dispatchEvent('drop', { dataTransfer: data });
}

/** Nhập file vào một workspace trống rồi so số phần tử với workspace gốc. */
async function expectSameCounts(bridge: Bridge, path: string, name: string): Promise<void> {
  const { id } = await bridge.call('workspace.create', {
    path: join(bridge.folder, `moi-${name}`),
    name,
  });
  const plan = await bridge.call(
    'import.read',
    { id: name, sources: [{ type: 'path', path }] },
    id,
  );
  const choices = plan.files.map((file) => ({
    file: file.id,
    collections: file.collections.map(() => 'add' as const),
    environments: file.environments.map(() => 'add' as const),
    requests: false,
    globals: 'missing' as const,
  }));
  await bridge.call('import.apply', { id: name, choices }, id);
  const tree = await bridge.call('workspace.tree', {}, id);
  const kinds = Object.values(tree.nodes).map((node) => node?.kind);
  const count = (kind: string) => kinds.filter((one) => one === kind).length;
  expect([
    count('collection'),
    count('folder'),
    count('request'),
    tree.environments.length,
  ]).toEqual([1, 1, 1, 1]);
}
