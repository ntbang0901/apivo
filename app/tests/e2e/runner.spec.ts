import { execFile } from 'node:child_process';
import { readFile, writeFile } from 'node:fs/promises';
import { dirname, join } from 'node:path';
import { promisify } from 'node:util';
import type { Page } from '@playwright/test';
import { blankConfig } from '../../src/features/runner/config';
import { blankCollection, blankField, blankRequest } from '../../src/state/blank';
import { expect, type TestWorkspace, test } from './app';

const row = (page: Page, name: string | RegExp) =>
  page.getByRole('listbox', { name: 'Kết quả từng request' }).getByRole('option', { name });
const button = (page: Page, name: string | RegExp) =>
  page.getByRole('button', { name, exact: typeof name === 'string' }).filter({ visible: true });
/** Dòng lệnh được build ra cùng chỗ với phần ruột. */
const program = join(
  dirname(process.env.S1POST_BRIDGE_BIN ?? join(import.meta.dirname, '../../../target/debug/x')),
  's1post',
);
const ended = (page: Page) => expect(button(page, 'Chạy lại')).toBeVisible({ timeout: 20_000 });

/** Test này hỏng ở đúng dòng thứ hai của file dữ liệu. */
const STRICT = "pm.test('Tên không quá dài', () => pm.expect(ten.length).to.be.below(9));";
const script = (check: string) => `const ten = pm.iterationData.get('ten');\n${check}`;

async function fillShop({ add, path }: TestWorkspace, server: string) {
  const shop = await add({ kind: 'collection', ...blankCollection('Kho sách') });
  const find = await add(
    {
      kind: 'request',
      ...blankRequest({
        name: 'Tìm sách',
        url: `${server}/echo`,
        params: [blankField({ name: 'ten', value: '{{ten}}' })],
        tags: ['nhanh'],
        scripts: { beforeRequest: '', afterResponse: script(STRICT) },
      }),
    },
    { parent: shop },
  );
  await add(
    { kind: 'request', ...blankRequest({ name: 'Xem kho', url: `${server}/books` }) },
    { parent: shop },
  );
  await writeFile(join(path, 'sach.csv'), 'ten\nSố đỏ\nDế Mèn phiêu lưu ký\nTắt đèn\n');
  return { shop, find };
}

/** Ô chọn file là của hệ điều hành, nên đặt sẵn cấu hình như lần trước người dùng đã chọn. */
const prepare = ({ call }: TestWorkspace, id: string, change: Parameters<typeof blankConfig>[0]) =>
  call('state.set', {
    key: `run ${id}`,
    value: { targets: [id], config: blankConfig(change), shown: null, view: 'setup' },
    app: false,
  });

async function openSetup(page: Page, name: string): Promise<void> {
  await page.getByRole('treeitem', { name }).click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Chạy…' }).click();
  await expect(page.getByRole('region', { name: 'Request sẽ chạy' })).toBeVisible();
}

test('ba vòng từ file CSV: thấy đúng dòng hỏng, sửa test rồi chạy lại riêng nó thì đạt', async ({
  openApp,
  workspace,
  server,
}) => {
  const { shop } = await fillShop(workspace, server.url);
  await prepare(workspace, shop, { data: 'sach.csv' });
  const page = await openApp();
  await openSetup(page, 'Kho sách');
  await expect(page.getByRole('cell', { name: 'Dế Mèn phiêu lưu ký' })).toBeVisible();
  await expect(page.getByText('Chạy 3 vòng, mỗi vòng một dòng.')).toBeVisible();
  await button(page, 'Chạy 2 request').click();
  await ended(page);
  await expect(page.getByText('6/6 request')).toBeVisible();

  await page.keyboard.press('F8');
  const detail = page.getByRole('region', { name: 'Chi tiết dòng đang chọn' });
  await expect(detail).toContainText('Vòng 2');
  await expect(detail).toContainText('Tên không quá dài');
  await detail.getByRole('button', { name: 'Tìm sách, dòng 2' }).click();
  await expect(page.locator('.cm-content').filter({ hasText: 'pm.test' })).toBeFocused();
  await page.keyboard.press('Meta+a');
  await page.keyboard.insertText(script(STRICT.replace('below(9)', 'below(30)')));

  await page.getByRole('tab', { name: 'Chạy Kho sách' }).click();
  await button(page, 'Chạy lại 1 cái hỏng').click();
  // Chạy đọc nội dung trong file, nên phải lưu test vừa sửa trước.
  await page.getByRole('dialog').getByRole('button', { name: 'Lưu rồi tiếp tục' }).click();
  await expect(page.getByText('1/1 request')).toBeVisible();
  await expect(row(page, 'Đạt, Tìm sách, 200')).toBeVisible();
  await expect(page.getByText('1 dòng mới hết hỏng')).toBeVisible();
  const sent = server.received.filter(({ path }) => path.startsWith('/echo'));
  expect(sent.map(({ path }) => decodeURIComponent(path)).at(-1)).toBe(
    '/echo?ten=Dế Mèn phiêu lưu ký',
  );
  expect(sent).toHaveLength(4);
});

test('dừng giữa chừng thì phần đã chạy vẫn xem được, đóng mở lại app vẫn còn', async ({
  openApp,
  workspace,
  server,
}) => {
  const shop = await workspace.add({ kind: 'collection', ...blankCollection('Chậm') });
  await workspace.add(
    { kind: 'request', ...blankRequest({ name: 'Nhanh', url: `${server.url}/books` }) },
    { parent: shop },
  );
  await workspace.add(
    { kind: 'request', ...blankRequest({ name: 'Đợi lâu', url: `${server.url}/slow?ms=30000` }) },
    { parent: shop },
  );
  let page = await openApp();
  await openSetup(page, 'Chậm');
  await button(page, 'Chạy 2 request').click();
  await expect(row(page, /Đạt, Nhanh/)).toBeVisible();
  await expect(page.getByText('Đang chạy Đợi lâu')).toBeVisible();
  // Đóng tab khi còn đang chạy thì hỏi, để chạy nền thì thanh trạng thái vẫn cho thấy.
  await page.keyboard.press('Meta+w');
  await page.getByRole('dialog').getByRole('button', { name: 'Chạy tiếp ở nền' }).click();
  await page
    .getByRole('contentinfo')
    .getByRole('button', { name: /Đang chạy 1\/2/ })
    .click();
  await button(page, 'Dừng').click();
  await ended(page);
  await expect(page.getByText('Đã dừng')).toBeVisible();
  await expect(row(page, /Đạt, Nhanh/)).toBeVisible();

  page = await openApp();
  await page.getByRole('treeitem', { name: 'Chậm' }).dblclick();
  await page.getByRole('tab', { name: 'Các lần chạy' }).click();
  await page.getByRole('option', { name: /Chậm, Đã dừng/ }).click();
  await expect(row(page, /Đạt, Nhanh/)).toBeVisible();
});

test('chọn nhãn thì chỉ chạy request mang nhãn, bốn vòng cùng lúc vẫn đúng dữ liệu từng vòng', async ({
  openApp,
  workspace,
  server,
}) => {
  const { shop, find } = await fillShop(workspace, server.url);
  const names = Array.from({ length: 24 }, (_, index) => `sách-${index}`);
  await writeFile(join(workspace.path, 'nhieu.csv'), `ten\n${names.join('\n')}\n`);
  const { doc, revision } = await workspace.call('item.read', { id: find });
  if (doc.kind !== 'request') throw new Error('phải là request');
  const check =
    "pm.test('Đúng tên của vòng này', () => pm.expect(pm.response.json().url).to.include(encodeURIComponent(ten)));";
  await workspace.call('item.save', {
    id: find,
    revision,
    doc: { ...doc, scripts: { beforeRequest: '', afterResponse: script(check) } },
  });
  await prepare(workspace, shop, { data: 'nhieu.csv', threads: 4 });
  const page = await openApp();
  await openSetup(page, 'Kho sách');
  // Khung bao ngoài đã vẽ vòng tiêu điểm, ô gõ bên trong không vẽ thêm vòng thứ hai.
  const tag = page.getByRole('textbox', { name: 'Thêm nhãn' }).filter({ visible: true });
  await tag.focus();
  await expect(tag).toHaveCSS('outline-style', 'none');
  await expect(tag.locator('..')).toHaveCSS('outline-style', 'solid');
  await button(page, 'Nhãn').click();
  await page
    .getByRole('menuitemcheckbox', { name: /nhanh/ })
    .or(page.getByRole('menuitem', { name: /nhanh/ }))
    .first()
    .click();
  await page.keyboard.press('Escape');
  await button(page, 'Chạy 1 request').click();
  await ended(page);
  await expect(page.getByText('Đạt hết')).toBeVisible();
  await expect(page.getByText('24/24 request')).toBeVisible();
  const paths = server.received.map(({ path }) => decodeURIComponent(path)).toSorted();
  expect(paths).toEqual(names.map((name) => `/echo?ten=${name}`).toSorted());
});

test('lưu cách chạy vào collection, lệnh cho CI chạy ra cùng kết quả', async ({
  bridge,
  openApp,
  workspace,
  server,
}) => {
  const { shop } = await fillShop(workspace, server.url);
  await prepare(workspace, shop, { data: 'sach.csv' });
  const page = await openApp();
  await openSetup(page, 'Kho sách');
  await button(page, 'Cách chạy đã lưu').click();
  await page.getByRole('menuitem', { name: 'Lưu thành cách chạy mới…' }).click();
  await page.getByRole('dialog').getByRole('textbox', { name: 'Tên' }).fill('Mỗi đêm');
  await page.getByRole('dialog').getByRole('button', { name: 'Lưu', exact: true }).click();
  await expect(button(page, 'Mỗi đêm')).toBeVisible();
  const saved = await workspace.call('item.read', { id: shop });
  expect(saved.doc).toMatchObject({ runs: [{ name: 'Mỗi đêm', data: 'sach.csv' }] });

  await button(page, 'Lệnh cho CI').click();
  const command = await page.getByRole('dialog').locator('pre').textContent();
  const report = join(workspace.path, 'ket-qua.json');
  const run = promisify(execFile)(
    '/bin/sh',
    ['-c', `s1post() { "${program}" "$@"; }; ${command} --report json=${report}`],
    // Không có dòng này thì lệnh mở kho thật trong thư mục nhà của người chạy test.
    { cwd: workspace.path, env: { ...process.env, S1POST_DATA: join(bridge.folder, 'data') } },
  );
  // Có test hỏng thì dòng lệnh phải thoát với mã khác 0, không thì CI không biết.
  await expect(run).rejects.toMatchObject({ code: 1 });
  await page.keyboard.press('Escape');

  await button(page, 'Chạy 2 request').click();
  await ended(page);
  await expect(page.getByText('1 request hỏng', { exact: true })).toBeVisible();
  const { run: result } = JSON.parse(await readFile(report, 'utf8'));
  expect(result.stats.requests).toMatchObject({ total: 6, failed: 0 });
  expect(result.stats.assertions).toMatchObject({ total: 3, failed: 1 });
});

test('xuất rồi mở lại: JUnit có đúng phép hỏng, JSON nhập lại thành một lần chạy', async ({
  openApp,
  workspace,
  server,
}) => {
  const { shop } = await fillShop(workspace, server.url);
  const { id } = await workspace.call('run.start', {
    targets: [shop],
    config: blankConfig({ data: 'sach.csv' }),
  });
  await expect
    .poll(async () => (await workspace.call('run.open', { run: id })).entry.state)
    .toBe('completed');
  const junit = join(workspace.path, 'ket-qua.xml');
  const json = join(workspace.path, 'ket-qua.json');
  await workspace.call('run.export', { run: id, format: 'junit', path: junit });
  await workspace.call('run.export', { run: id, format: 'json', path: json });
  const xml = await readFile(junit, 'utf8');
  expect(xml.match(/<failure/g)).toHaveLength(1);
  expect(xml).toContain('Tên không quá dài');

  await workspace.call('run.import', { path: json });
  const page = await openApp();
  await page.getByRole('treeitem', { name: 'Kho sách' }).dblclick();
  await page.keyboard.press('Meta+k');
  await page.keyboard.type('Xem các lần chạy collection');
  await page.keyboard.press('Enter');
  const runs = page.getByRole('listbox', { name: 'Các lần chạy' }).getByRole('option');
  await expect(runs).toHaveCount(2);
  await runs.first().getByRole('checkbox').click();
  await button(page, 'Xóa').click();
  await expect(runs).toHaveCount(1);
  await button(page, 'Hoàn tác').click();
  await expect(runs).toHaveCount(2);
});

test('sửa test rồi chạy lại với response cũ, không gửi lại request', async ({
  openApp,
  workspace,
  server,
}) => {
  await fillShop(workspace, server.url);
  const page = await openApp();
  await page.getByRole('treeitem', { name: 'Kho sách' }).click();
  await page.getByRole('treeitem', { name: 'Xem kho' }).dblclick();
  await page.keyboard.press('Meta+Enter');
  await expect(page.getByText('200 OK')).toBeVisible();
  const response = page.getByRole('tablist', { name: 'Các mục của response' });
  await response.getByRole('tab', { name: 'Kết quả test' }).click();
  await button(page, 'Viết bằng script').click();
  await page.locator('.cm-content').filter({ visible: true }).last().click();
  await page.keyboard.press('Meta+a');
  await page.keyboard.insertText(
    "pm.test('Có 24 cuốn', () => pm.expect(pm.response.json().total).to.eql(24));",
  );
  await button(page, 'Chạy lại test').first().click();
  await expect(page.getByText('Đã chạy lại test: 1/1 đạt')).toBeVisible();
  await expect(page.getByText('Có 24 cuốn').last()).toBeVisible();
  expect(server.received).toHaveLength(1);
});

test('đổi thứ tự bằng phím và bằng cách kéo, chạy nhiều mục đang chọn, chạy ngay như lần trước', async ({
  openApp,
  workspace,
  server,
}) => {
  const add = async (parent: string, ...names: string[]) => {
    for (const name of names) {
      const doc = blankRequest({ name, url: `${server.url}/${name}` });
      await workspace.add({ kind: 'request', ...doc }, { parent });
    }
  };
  const first = await workspace.add({ kind: 'collection', ...blankCollection('Một') });
  const second = await workspace.add({ kind: 'collection', ...blankCollection('Hai') });
  await add(first, 'a', 'b', 'c');
  await add(second, 'd');
  const paths = () => server.received.splice(0).map(({ path }) => path.slice(1));
  const page = await openApp();

  await openSetup(page, 'Một');
  const list = page.getByRole('listbox', { name: 'Request sẽ chạy' });
  await list.getByRole('option', { name: 'GET c' }).click();
  await page.keyboard.press('Alt+ArrowUp');
  await page.keyboard.press('Alt+ArrowUp');
  await expect(list.getByRole('option').first()).toHaveAccessibleName('GET c');
  await list
    .getByRole('option', { name: 'GET a' })
    .dragTo(list.getByRole('option', { name: 'GET b' }), {
      targetPosition: { x: 60, y: 24 },
    });
  await expect(list.getByRole('option').last()).toHaveAccessibleName('GET a');
  await button(page, 'Chạy 3 request').click();
  await ended(page);
  expect(paths()).toEqual(['c', 'b', 'a']);

  // Lần trước chạy theo thứ tự nào thì "Chạy ngay" theo đúng thứ tự đó.
  await page.getByRole('treeitem', { name: 'Một' }).dblclick();
  await button(page, 'Chạy').click({ modifiers: ['Alt'] });
  await expect(page.getByText('3/3 request')).toBeVisible();
  await expect.poll(() => server.received.length).toBe(3);
  expect(paths()).toEqual(['c', 'b', 'a']);

  await page.getByRole('treeitem', { name: 'Một' }).click();
  await page.getByRole('treeitem', { name: 'Hai' }).click({ modifiers: ['Meta'] });
  await page.keyboard.press('Meta+Shift+R');
  await button(page, 'Chạy 4 request').click();
  await ended(page);
  // Collection đứng trước trong cây thì chạy trước, và chỗ vừa xếp lại khi chạy riêng Một không lẫn sang.
  expect(paths()).toEqual(['a', 'b', 'c', 'd']);
});
