import { copyFile, mkdir, readdir, readFile, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import type { Locator, Page } from '@playwright/test';
import { blankGrpc } from '../../src/features/grpc/blank';
import { blankCollection, blankEnvironment, blankField, blankRequest } from '../../src/state/blank';
import { expect, test } from './app';
import { chooseMethod, code, methodBox, openSaved, pickPath, tab } from './grpcPage';
import { startGrpc } from './grpcServer';

const PROTO = join(import.meta.dirname, '../../../crates/testkit/grpc');

const address = (page: Page) =>
  page.getByRole('combobox', { name: 'Địa chỉ' }).filter({ visible: true });
const editor = (page: Page) =>
  page.getByRole('textbox', { name: 'Message' }).filter({ visible: true });
const invoke = (page: Page) =>
  page.getByRole('button', { name: 'Gọi', exact: true }).filter({ visible: true }).click();
const shows = (page: Page, text: string | RegExp) =>
  expect(page.getByText(text).filter({ visible: true }).first()).toBeVisible();
const messages = (page: Page) => page.getByRole('listbox', { name: 'Các tin' });
const count = (page: Page, text: string | RegExp) =>
  expect(page.getByText(/^[\d.]+ tin( khớp)?$/)).toHaveText(text);

async function newGrpc(page: Page): Promise<void> {
  await page.keyboard.press('Meta+k');
  await page.keyboard.type('Request gRPC mới');
  await page.keyboard.press('Enter');
  await expect(address(page)).toBeFocused();
}

test('dán địa chỉ, chọn method, soạn bằng gợi ý, gọi, lưu rồi mở lại khi server đã tắt', async ({
  openApp,
  workspace,
}) => {
  const server = await startGrpc();
  const parent = await workspace.add({ kind: 'collection', ...blankCollection('Cửa hàng') });
  await workspace.add(
    { kind: 'request', ...blankRequest({ name: 'Lấy sách', url: 'http://a.test' }) },
    { parent },
  );
  const page = await openApp();
  await newGrpc(page);
  await page.keyboard.insertText(server.host);
  await page.keyboard.press('Tab');
  await chooseMethod(page, 'Echo');
  await expect(editor(page)).toContainText('customer_name');

  await editor(page).click();
  await page.keyboard.press('Meta+a');
  await page.keyboard.type('{"cus');
  await page.getByRole('option', { name: /customer_name/ }).click();
  await page.keyboard.type('Lan');
  await expect(editor(page)).toHaveText('{"customer_name": "Lan"}');

  await invoke(page);
  await code(page, '0 OK');
  await shows(page, /"customer_name"/);
  expect(server.of('Echo')).toHaveLength(1);
  expect(server.of('Echo')[0]?.messages[0]?.includes('Lan')).toBe(true);

  await page.keyboard.press('Meta+s');
  const dialog = page.getByRole('dialog', { name: 'Lưu mục' });
  await dialog.getByRole('textbox', { name: 'Tên' }).fill('Đặt đơn');
  await dialog.getByText('Cửa hàng').click();
  await dialog.getByRole('button', { name: 'Lưu', exact: true }).click();
  await expect(dialog).toHaveCount(0);
  server.stop();

  await openApp();
  await page.getByRole('treeitem', { name: /Cửa hàng/ }).click();
  await page.getByRole('treeitem', { name: /Đặt đơn/ }).click();
  await expect(address(page)).toHaveValue(server.host);
  await expect(editor(page)).toHaveText('{"customer_name": "Lan"}');
  await methodBox(page).click();
  await expect(page.getByRole('option')).toHaveCount(7);
});

test('server không bật reflection: chọn file .proto, chỉ thư mục còn thiếu rồi gọi được', async ({
  openApp,
  workspace,
  bridge,
}) => {
  const server = await startGrpc({ reflection: false });
  const source = join(bridge.folder, 'protos');
  for (const file of ['api/shop.proto', 'api/shared/money.proto', 'vendor/common/page.proto']) {
    await mkdir(join(source, file, '..'), { recursive: true });
    await copyFile(join(PROTO, file), join(source, file));
  }
  const page = await openSaved({ workspace, openApp }, { name: 'Đơn hàng', url: server.host });
  await methodBox(page).click();
  await shows(page, 'Server không bật reflection. Chọn file .proto để có danh sách method');
  await page.getByRole('button', { name: 'Chọn file .proto' }).click();

  await page.getByRole('button', { name: 'Thêm file…' }).click();
  await pickPath(page, join(source, 'api/shop.proto'));
  await page.getByRole('button', { name: 'Chép vào workspace' }).click();
  // Nút làm tiếp phải thấy ngay, không nằm dưới mép khung.
  const choose = page.getByRole('button', { name: 'Chọn thư mục chứa common/page.proto' });
  await expect(choose).toBeInViewport({ ratio: 1 });
  // File import nằm ngay cạnh file được chọn thì đã được chép theo, chỉ còn file ở nhánh khác.
  await expect(page.getByRole('list', { name: 'Chỗ hỏng trong định nghĩa' })).not.toContainText(
    'shared/money.proto',
  );
  await choose.click();
  await pickPath(page, join(source, 'vendor'));
  await expect(page.getByRole('list', { name: 'Chỗ hỏng trong định nghĩa' })).toHaveCount(0);

  await chooseMethod(page, 'Echo');
  await tab(page, /^Message/).click();
  await editor(page).fill('{"customer_name": "Mai"}');
  await page.keyboard.press('Meta+Enter');
  await code(page, '0 OK');

  // Sửa file ở app khác rồi quay lại thì danh sách method theo file mới.
  const copy = await findFile(workspace.path, 'shop.proto');
  const text = await readFile(copy, 'utf8');
  await writeFile(copy, text.replace('rpc Echo(Order)', 'rpc Repeat(Order)'));
  await page.evaluate(() => window.dispatchEvent(new Event('focus')));
  await methodBox(page).click();
  await expect(page.getByRole('option', { name: /^Repeat/ })).toBeVisible();
});

async function findFile(folder: string, name: string): Promise<string> {
  const entries = await readdir(folder, { recursive: true, withFileTypes: true });
  const found = entries.find((entry) => entry.isFile() && entry.name === name);
  if (!found) throw new Error(`không thấy ${name}`);
  return join(found.parentPath, found.name);
}

async function send(page: Page, text: string): Promise<void> {
  await editor(page).fill(text);
  await page.getByRole('button', { name: 'Gửi tin' }).filter({ visible: true }).click();
}

test('luồng hai chiều: gửi ba tin, lọc, tìm, xóa rồi khôi phục, kết thúc và xem trailer', async ({
  openApp,
  workspace,
}) => {
  const server = await startGrpc();
  const chat = { name: 'Trò chuyện', url: server.host, method: 'shop.v1.Orders/Chat' };
  const page = await openSaved({ workspace, openApp }, chat);
  await invoke(page);
  await expect(methodBox(page)).toContainText('hai chiều');
  for (const name of ['Một', 'Hai', 'Ba']) await send(page, `{"customer_name": "${name}"}`);
  // Bấm nút gửi không lấy con trỏ khỏi khung soạn.
  await expect(editor(page)).toBeFocused();
  await expect.poll(() => server.of('Chat')[0]?.messages.length).toBe(3);
  await expect(messages(page).getByRole('option', { name: /Tin nhận/ })).toHaveCount(3);

  await page.getByRole('combobox', { name: 'Chiều của tin' }).click();
  await page.getByRole('option', { name: 'Tin nhận', exact: true }).click();
  await count(page, '3 tin khớp');
  await page.getByRole('searchbox', { name: 'Tìm trong tin' }).fill('Hai');
  await count(page, '1 tin khớp');
  await page.getByRole('searchbox', { name: 'Tìm trong tin' }).fill('');
  await page.getByRole('combobox', { name: 'Chiều của tin' }).click();
  await page.getByRole('option', { name: 'Mọi chiều' }).click();

  await page.getByRole('button', { name: 'Xóa mọi tin' }).click();
  await count(page, '0 tin');
  await page.getByRole('button', { name: 'Hoàn tác' }).click();
  await expect(messages(page).getByRole('option', { name: /Tin nhận/ })).toHaveCount(3);

  await page.getByRole('button', { name: 'Kết thúc gửi' }).click();
  await code(page, '0 OK');
  await shows(page, 'Server đóng: 0 OK');
  // Dòng nói việc của kết nối không phải tin, nên không ghi cỡ.
  await expect(messages(page).getByRole('option', { name: /Server đóng/ })).not.toContainText(
    /\d B$/,
  );
  await tab(page, /^Trailers/).click();
  await shows(page, 'x-cost');

  await invoke(page);
  await send(page, '{"customer_name": "Bốn"}');
  await page.getByRole('button', { name: /^Hủy/ }).filter({ visible: true }).click();
  await expect.poll(() => server.of('Chat')[1]?.cancelled).toBe(true);
  server.stop();
});

test('tin đã soạn: đổi tên, đổi chỗ, xóa bằng phím, rồi gửi nhiều tin cho server', async ({
  openApp,
  workspace,
}) => {
  const server = await startGrpc();
  const collect = {
    name: 'Gom đơn',
    url: server.host,
    method: 'shop.v1.Orders/Collect',
    messages: [
      { name: '', text: '{"customer_name": "Một"}' },
      { name: 'Hai', text: '{"customer_name": "Hai"}' },
    ],
  };
  const page = await openSaved({ workspace, openApp }, collect);
  // Mở request đã lưu chưa hỏi server; hỏi ở đây để biết method nhận nhiều tin.
  await page.getByRole('button', { name: 'Tải định nghĩa' }).click();
  await expect(methodBox(page)).toContainText('client gửi nhiều');
  const list = page.getByRole('list', { name: 'Các tin đã soạn' });
  const named = (name: string) => list.getByRole('button', { name, exact: true });

  // Bấm chuột rồi dùng phím ngay, không phải Tab tới lại.
  await named('Hai').click();
  await page.keyboard.press('F2');
  await page.getByRole('textbox', { name: 'Tên mới' }).fill('Đơn gấp 🚚');
  await page.keyboard.press('Enter');
  // Con trỏ ở lại trên tin, và đi theo tin khi đổi chỗ.
  const first = list.getByRole('listitem').first();
  await page.keyboard.press('Alt+ArrowUp');
  await expect(first).toContainText('Đơn gấp');
  await page.keyboard.press('Alt+ArrowDown');
  await expect(first).toContainText('Tin 1');
  await page.keyboard.press('Alt+ArrowUp');
  await expect(named('Đơn gấp 🚚')).toBeFocused();
  await page.keyboard.press('Delete');
  await expect(list.getByRole('listitem')).toHaveCount(1);
  await page.getByRole('button', { name: 'Hoàn tác' }).click();
  await expect(list.getByRole('listitem')).toHaveCount(2);

  await page.keyboard.press('Meta+Enter');
  await page.getByRole('button', { name: 'Gửi hết các tin' }).click();
  await expect.poll(() => server.of('Collect')[0]?.messages.length).toBe(2);
  await page.getByRole('button', { name: 'Kết thúc gửi' }).click();
  await code(page, '0 OK');
  await expect(page.getByRole('tab', { name: 'Phản hồi' })).toHaveAttribute(
    'aria-selected',
    'true',
  );
  server.stop();
});

test('quá hạn chờ thì giữ tin đã gửi; TLS sai thì có nút thử lại đúng cách', async ({
  openApp,
  workspace,
  bridge,
}) => {
  const plain = await startGrpc();
  const secure = await startGrpc({ tlsIn: bridge.folder });
  const page = await openSaved(
    { workspace, openApp },
    {
      name: 'Chờ',
      url: plain.host,
      method: 'shop.v1.Orders/Wait',
      options: { deadlineMs: 300, serverName: '', showDefaults: false, maxMessageMb: null },
      messages: [{ name: '', text: '{"customer_name": "giữ lại"}' }],
    },
  );
  await invoke(page);
  await code(page, '4 DEADLINE_EXCEEDED');
  await expect(messages(page).getByRole('option', { name: /giữ lại/ })).toBeVisible();

  await chooseMethod(page, 'Echo');
  await address(page).fill(`grpcs://${secure.host}`);
  await invoke(page);
  await shows(page, /chứng chỉ/i);
  await expect(page.getByRole('button', { name: 'Mở trang Chứng chỉ' })).toBeVisible();
  await page
    .getByRole('button', { name: 'Bỏ kiểm tra chứng chỉ cho request này rồi gọi lại' })
    .click();
  await code(page, '0 OK');
  await tab(page, /^Cài đặt/).click();
  await expect(page.getByRole('combobox', { name: 'Kiểm tra chứng chỉ của server' })).toContainText(
    'Tắt',
  );

  await address(page).fill(`grpc://${secure.host}`);
  await invoke(page);
  await page.getByRole('button', { name: 'Thử lại với TLS' }).click();
  await code(page, '0 OK');
  await expect(address(page)).toHaveValue(`grpcs://${secure.host}`);

  await address(page).fill(`grpcs://${plain.host}`);
  await invoke(page);
  await page.getByRole('button', { name: 'Thử lại không TLS' }).click();
  await code(page, '0 OK');
  plain.stop();
  secure.stop();
});

test('trước khi gọi: hỏi câu hỏi nằm trong tin, rồi xác nhận ở môi trường thật', async ({
  openApp,
  workspace,
}) => {
  const server = await startGrpc();
  await workspace.add({
    kind: 'environment',
    ...blankEnvironment('Đang chạy thật'),
    careful: true,
    confirmChanges: true,
  });
  const page = await openSaved(
    { workspace, openApp },
    {
      name: 'Đặt thật',
      url: server.host,
      method: 'shop.v1.Orders/Echo',
      messages: [{ name: '', text: '{"customer_name": "{{?Tên khách}}"}' }],
    },
  );
  await page.getByRole('button', { name: /^Môi trường:/ }).click();
  await page
    .getByRole('dialog', { name: 'Chọn môi trường' })
    .getByRole('button', { name: /Đang chạy thật/ })
    .first()
    .click();

  await invoke(page);
  const confirm = page.getByRole('dialog', { name: 'Gọi Echo trong Đang chạy thật?' });
  await confirm.getByRole('button', { name: 'Hủy' }).click();
  await expect(confirm).toHaveCount(0);
  expect(server.of('Echo')).toHaveLength(0);

  await invoke(page);
  await confirm.getByRole('button', { name: 'Vẫn gọi' }).click();
  const asked = page.getByRole('dialog', { name: 'Điền trước khi gửi' });
  await asked.getByRole('textbox', { name: 'Tên khách' }).fill('Lan');
  await asked.getByRole('button', { name: 'Gửi' }).click();
  await code(page, '0 OK');
  expect(server.of('Echo')).toHaveLength(1);
  expect(server.of('Echo')[0]?.messages[0]?.includes('Lan')).toBe(true);

  // Request gRPC chưa chạy script và chưa cho request khác lấy giá trị, nên không mời làm hai việc đó.
  const answered = page.getByRole('textbox', { name: 'Body của response' });
  await answered.getByText('"customer_name"').click({ button: 'right' });
  await expect(page.getByRole('menuitem', { name: 'Chép giá trị' })).toBeVisible();
  await expect(page.getByRole('menuitem', { name: 'Lưu vào biến…' })).toBeVisible();
  await expect(page.getByRole('menuitem', { name: /kiểm tra|Chép biến lấy/ })).toHaveCount(0);
  server.stop();
});

test('collection chỉ có request gRPC thì trang chạy không nói là trống', async ({
  openApp,
  workspace,
}) => {
  const parent = await workspace.add({ kind: 'collection', ...blankCollection('Chỉ gRPC') });
  await workspace.add(blankGrpc({ name: 'Đặt đơn', url: 'localhost:1' }), { parent });
  const page = await openApp();
  await page.getByRole('treeitem', { name: /Chỉ gRPC/ }).click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Chạy…' }).click();
  await shows(page, 'Bỏ qua 1 mục Request gRPC, chưa chạy được cả bộ.');
  await shows(page, 'Chưa có gì chạy được ở đây');
  await expect(page.getByText('Chưa có request nào')).toHaveCount(0);
});

const VALUE = 'khoa-ket-grpc/rat+bi mat=2026';
const FORMS = [VALUE, encodeURIComponent(VALUE), Buffer.from(VALUE).toString('base64')];

async function leaksIn(folder: string): Promise<string[]> {
  const entries = await readdir(folder, { recursive: true, withFileTypes: true });
  const leaks: string[] = [];
  for (const { parentPath, name } of entries.filter((entry) => entry.isFile())) {
    const content = await readFile(join(parentPath, name));
    if (FORMS.some((form) => content.includes(form))) leaks.push(join(parentPath, name));
  }
  return leaks;
}

test('mục của két đi tới server, không nằm lại trong file, console hay màn hình', async ({
  openApp,
  workspace,
  bridge,
}) => {
  const server = await startGrpc();
  await bridge.call('vault.add', { name: 'Khóa gRPC', value: VALUE, domains: [] });
  await bridge.call('vault.add', { name: 'Khóa riêng', value: 'chi-mot-may', domains: ['a.test'] });
  const secret = '{{vault:Khóa gRPC}}';
  const page = await openSaved(
    { workspace, openApp },
    {
      name: 'Bí mật',
      url: server.host,
      method: 'shop.v1.Orders/Echo',
      metadata: [blankField({ name: 'x-khoa', value: secret })],
      messages: [{ name: '', text: `{"customer_name": "${secret}"}` }],
    },
  );
  await invoke(page);
  await code(page, '0 OK');
  const [call] = server.of('Echo');
  expect(Buffer.from(String(call?.headers['x-khoa']), 'latin1').toString()).toBe(VALUE);
  expect(call?.messages[0]?.includes(VALUE)).toBe(true);

  await page
    .getByRole('contentinfo')
    .getByRole('button', { name: /Console/ })
    .click();
  const log = page.getByRole('log', { name: 'Console' });
  await log.getByRole('button', { name: /requestMetadata/ }).click();
  await log.getByRole('button', { name: /x-khoa/ }).click();
  await expect(log).toContainText('x-khoa');
  await expect(log).not.toContainText(VALUE);
  await page.keyboard.press('Meta+s');
  expect(await leaksIn(bridge.folder)).toEqual([]);

  await tab(page, /^Metadata/)
    .first()
    .click();
  const value = page.getByRole('combobox', { name: 'Giá trị, dòng 1' }).filter({ visible: true });
  await value.fill('{{vault:Khóa riêng}}');
  await invoke(page);
  await shows(page, /không được phép gửi tới/);
  expect(server.of('Echo')).toHaveLength(1);
  server.stop();
});

test('hai mươi nghìn tin vẫn cuộn, tìm và gõ mượt', async ({ openApp, workspace }) => {
  test.setTimeout(90_000);
  const server = await startGrpc();
  const page = await openSaved(
    { workspace, openApp },
    {
      name: 'Nhiều tin',
      url: server.host,
      method: 'shop.v1.Orders/Spread',
      messages: [{ name: '', text: '{"customer_name": "đơn", "cash": 20000}' }],
    },
  );
  const started = Date.now();
  await invoke(page);
  await count(page, /^20\.00\d tin$/);
  await code(page, '0 OK');
  const received = Date.now() - started;
  expect(await messages(page).getByRole('option').count()).toBeLessThan(100);

  const scrolled = await frames(page, messages(page), async () => {
    for (let step = 0; step < 30; step++) await page.mouse.wheel(0, 2000);
  });
  const typed = await frames(page, editor(page), async () => {
    await page.keyboard.press('End');
    await page.keyboard.type('          ', { delay: 30 });
  });
  const searching = Date.now();
  await page.getByRole('searchbox', { name: 'Tìm trong tin' }).fill('"id": "19999"');
  await count(page, '1 tin khớp');
  const found = Date.now() - searching;
  test.info().annotations.push({
    type: 'số đo',
    description: `nhận ${received} ms, khung dài nhất khi cuộn ${scrolled} ms, khi gõ ${typed} ms, tìm ${found} ms`,
  });
  expect(scrolled).toBeLessThan(250);
  expect(typed).toBeLessThan(250);
  expect(found).toBeLessThan(3000);
  server.stop();
});

/** Khoảng cách dài nhất giữa hai khung hình trong lúc `act` chạy. */
async function frames(page: Page, over: Locator, act: () => Promise<void>): Promise<number> {
  await over.click();
  await page.evaluate(() => {
    const watch = { last: performance.now(), longest: 0, on: true };
    Object.assign(window, { watch });
    const tick = (at: number) => {
      watch.longest = Math.max(watch.longest, at - watch.last);
      watch.last = at;
      if (watch.on) requestAnimationFrame(tick);
    };
    requestAnimationFrame(tick);
  });
  await act();
  return page.evaluate(() => {
    const { watch } = window as unknown as { watch: { longest: number; on: boolean } };
    watch.on = false;
    return Math.round(watch.longest);
  });
}
