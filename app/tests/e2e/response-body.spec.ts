import { readFile } from 'node:fs/promises';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import { blankField, blankRequest } from '../../src/state/blank';
import { expect, test } from './app';
import { fillSample } from './sample';

const body = (page: Page) =>
  page.getByRole('textbox', { name: 'Body của response' }).filter({ visible: true });
const address = (page: Page) =>
  page.getByRole('combobox', { name: 'Địa chỉ' }).filter({ visible: true });
const menuItem = (page: Page, name: string) => page.getByRole('menuitem', { name, exact: true });

/** Mở một request mới, gửi tới địa chỉ này và chờ có kết quả. */
async function get(page: Page, url: string) {
  await page.keyboard.press('Meta+t');
  await expect(address(page)).toBeFocused();
  await page.keyboard.type(url);
  await page.keyboard.press('Enter');
  await expect(page.getByText('200 OK').filter({ visible: true })).toBeVisible();
}

test('tìm chữ trong cả body, kể cả phần chưa cuộn tới', async ({ openApp, server }) => {
  const page = await openApp();
  await get(page, `${server.url}/books`);
  await body(page).click();
  await page.keyboard.press('Meta+ArrowUp');
  await page.keyboard.press('Meta+f');
  const find = page.getByRole('search', { name: 'Tìm trong body' });
  await expect(find.getByRole('textbox')).toBeFocused();

  await page.keyboard.type('dế mèn');
  await expect(find.getByRole('status')).toHaveText('1/6');
  await page.keyboard.press('Enter');
  await expect(find.getByRole('status')).toHaveText('2/6');
  await page.keyboard.press('Shift+Enter');
  await page.keyboard.press('Shift+Enter');
  await expect(find.getByRole('status')).toHaveText('6/6');
  await expect(body(page).getByText('"id": 1020')).toBeInViewport();

  await find.getByRole('button', { name: 'Phân biệt hoa thường' }).click();
  await expect(find.getByRole('status')).toHaveText('Không có chỗ khớp');
  await find.getByRole('button', { name: 'Biểu thức chính quy' }).click();
  await find.getByRole('textbox').fill('"id": 10(0');
  await expect(find.getByRole('status')).toHaveText('Biểu thức sai');
  await expect(find.getByRole('alert')).toHaveText('Biểu thức chính quy viết sai');
  await find.getByRole('textbox').fill('"id": 10[01]\\d');
  await expect(find.getByRole('status')).toHaveText('1/20');

  await page.keyboard.press('Escape');
  await expect(find).toBeHidden();
  await expect(body(page)).toBeFocused();
});

test('lọc bằng JSONPath có gợi ý, đổi sang jq, viết sai thì kết quả cũ còn nguyên rồi bỏ lọc', async ({
  openApp,
  server,
}) => {
  const page = await openApp();
  await get(page, `${server.url}/books`);
  await body(page).click();
  await page.keyboard.press('Meta+Alt+f');
  const bar = page.getByRole('search', { name: 'Lọc body' });
  const input = bar.getByRole('combobox');
  await expect(input).toBeFocused();

  await page.keyboard.type('$.it');
  await expect(page.getByRole('option', { name: 'items' })).toBeVisible();
  await page.keyboard.press('Tab');
  await expect(input).toHaveValue('$.items');
  await page.keyboard.type('[?@.price > 76000].ti');
  await expect(page.getByRole('option')).toHaveText(['title']);
  await page.keyboard.press('Tab');
  await page.keyboard.press('Enter');
  await expect(bar.getByRole('status')).toHaveText('3 kết quả');
  await expect(body(page)).toHaveText(/^\[\s*"Số đỏ",\s*"Tắt đèn",\s*"Chí Phèo"\s*\]$/);

  await input.fill('.items | map(.price) | add');
  await expect(bar.getByRole('radio', { name: 'jq' })).toBeChecked();
  await page.keyboard.press('Enter');
  await expect(body(page)).toHaveText('1494000');

  await input.fill('.items | nope(');
  await page.keyboard.press('Enter');
  await expect(page.getByRole('alert')).toBeVisible();
  await expect(body(page)).toHaveText('1494000');

  await bar.getByRole('button', { name: 'Bỏ lọc' }).click();
  await expect(body(page)).toContainText('"total": 24');
  await bar.getByRole('button', { name: 'Biểu thức vừa dùng' }).click();
  await page.getByRole('menuitem', { name: /map\(\.price\)/ }).click();
  await expect(body(page)).toHaveText('1494000');
});

test('XPath lọc được XML có không gian tên mặc định và trang HTML', async ({ openApp, server }) => {
  const page = await openApp();
  await get(page, `${server.url}/feed.xml`);
  await expect(body(page)).toContainText('<price>45000</price>');
  await body(page).click();
  await page.keyboard.press('Meta+Alt+f');
  await page.getByRole('combobox', { name: 'XPath' }).fill('//entry[price > 50000]/title/text()');
  await page.keyboard.press('Enter');
  await expect(body(page)).toHaveText('Tắt đèn');

  await get(page, `${server.url}/site`);
  await expect(body(page)).toContainText('Số đỏ');
  await page.keyboard.press('Meta+Alt+f');
  const input = page.getByRole('combobox', { name: 'XPath' }).filter({ visible: true });
  await input.fill('//li[@class="book"]/text()');
  await page.keyboard.press('Enter');
  await expect(body(page)).toHaveText('Số đỏTắt đèn');
});

test('lưu một giá trị vào biến bí mật rồi dùng ở request khác', async ({
  openApp,
  workspace,
  server,
}) => {
  const { collection } = await fillSample(workspace, server.url);
  await workspace.add(
    {
      kind: 'request',
      ...blankRequest({
        name: 'Dùng token',
        url: `${server.url}/echo`,
        headers: [blankField({ name: 'X-Token', value: '{{session_token}}' })],
      }),
    },
    { parent: collection },
  );
  const page = await openApp();
  await get(page, `${server.url}/login`);
  await body(page).getByText('"abc123"').click();
  await expect(page.getByText('$.token', { exact: true })).toBeVisible();
  await body(page).getByText('"abc123"').click({ button: 'right' });
  await menuItem(page, 'Lưu vào biến…').click();
  const dialog = page.getByRole('dialog', { name: 'Lưu vào biến' });
  await expect(dialog.getByRole('switch', { name: 'Là bí mật' })).toBeChecked();
  await dialog.getByRole('textbox', { name: 'Tên biến' }).fill('session_token');
  await dialog.getByRole('combobox', { name: 'Lưu ở' }).click();
  await page.getByRole('option', { name: 'Biến toàn cục' }).click();
  await dialog.getByRole('button', { name: 'Lưu', exact: true }).click();
  await expect(dialog).toBeHidden();

  await page.getByRole('treeitem', { name: /API cửa hàng/ }).click();
  await page.getByRole('treeitem', { name: /Dùng token/ }).dblclick();
  await page.getByRole('button', { name: 'Gửi', exact: true }).filter({ visible: true }).click();
  await expect
    .poll(() => server.received.at(-1)?.headers['x-token'], { message: 'server nhận được token' })
    .toBe('abc123');
});

test('mở link thành request mới: header chỉ đi theo khi người dùng muốn và cùng máy chủ', async ({
  openApp,
  bridge,
  workspace,
  server,
}) => {
  const settings = await bridge.call('settings.get', {});
  await bridge.call('settings.set', {
    settings: { ...settings, response: { ...settings.response, keepLinkHeaders: true } },
  });
  const { collection } = await fillSample(workspace, server.url);
  await workspace.add(
    {
      kind: 'request',
      ...blankRequest({
        name: 'Có link',
        url: '{{host}}/links',
        headers: [blankField({ name: 'X-Trace', value: 'thu-1' })],
        auth: { type: 'noauth' },
      }),
    },
    { parent: collection },
  );
  const page = await openApp();
  await page.getByRole('treeitem', { name: /API cửa hàng/ }).click();
  await page.getByRole('treeitem', { name: /Có link/ }).dblclick();
  await page.getByRole('button', { name: 'Gửi', exact: true }).click();
  await body(page)
    .getByText(`${server.url}/echo?page=2`)
    .click({ modifiers: ['Meta'] });
  await expect(address(page)).toHaveText(`${server.url}/echo?page=2`);
  await page.keyboard.press('Meta+Enter');
  await expect(body(page)).toContainText('"x-trace": "thu-1"');
  await expect(body(page)).toContainText('"x-client": "s1post"');

  await page.getByRole('tab', { name: /Có link/ }).click();
  await body(page).getByText('localhost').click({ button: 'right' });
  await menuItem(page, 'Mở link thành request mới').click();
  await expect(address(page)).toHaveText('http://localhost:1/x?a=1&b=2');
  await expect(page.getByText('Link này sang máy chủ khác')).toBeVisible();
  await page
    .getByRole('tab', { name: /^Headers/ })
    .filter({ visible: true })
    .first()
    .click();
  await expect(page.getByText('thu-1').filter({ visible: true })).toHaveCount(0);
  await expect(page.getByRole('checkbox', { name: /X-Client/ })).not.toBeChecked();
});

test('thêm dòng kiểm tra từ một giá trị, chạy được ngay và hoàn tác được', async ({
  openApp,
  server,
}) => {
  const page = await openApp();
  await get(page, `${server.url}/books`);
  await body(page).getByText('"id": 1001').getByText('1001').click();
  await page.getByRole('button', { name: 'Làm gì với chỗ này' }).click();
  await menuItem(page, 'Kiểm tra giá trị này').click();
  await expect(page.getByText('Đã thêm 1 dòng vào bảng Kiểm tra')).toBeVisible();
  await expect(page.getByRole('menu')).toHaveCount(0);
  await page.keyboard.press('Meta+Enter');
  const response = page.getByRole('tablist', { name: 'Các mục của response' });
  await response.getByRole('tab', { name: /^Kết quả test/ }).click();
  await expect(page.getByText('$.items[1].id equals 1001')).toBeVisible();

  await page.getByRole('button', { name: 'Hoàn tác' }).click();
  await page.keyboard.press('Meta+Enter');
  await expect(response.getByRole('tab', { name: 'Kết quả test', exact: true })).toBeVisible();
});

test('lưu ra file: body gốc, bản đang lọc và cả response kèm header', async ({
  openApp,
  bridge,
  server,
}) => {
  const page = await openApp();
  await get(page, `${server.url}/report`);
  const save = async (entry: string, name: string, path: string) => {
    await page.getByRole('button', { name: 'Lưu body thành file…' }).click();
    await menuItem(page, entry).click();
    const input = page.getByRole('dialog', { name: 'Lưu response' }).getByRole('textbox');
    await expect(input).toHaveValue(name);
    await input.fill(path);
    await page.keyboard.press('Enter');
    await expect(page.getByText(path)).toBeVisible();
    await page.getByRole('button', { name: 'Đóng', exact: true }).click();
    return readFile(path, 'utf8');
  };
  const at = (name: string) => join(bridge.folder, name);
  expect(await save('Body gốc…', 'báo cáo.json', at('goc.json'))).toBe('{"total":3}');
  expect(await save('Body đã làm đẹp…', 'báo cáo.json', at('dep.json'))).toBe(
    '{\n    "total": 3\n}',
  );
  const whole = await save('Cả response, gồm header…', 'báo cáo.http', at('ca.http'));
  expect(whole).toMatch(/^HTTP\/1\.1 200 OK\r\n[\s\S]*content-type: application\/json/i);
  expect(whole.endsWith('\r\n\r\n{"total":3}')).toBe(true);

  await page.keyboard.press('Meta+Alt+f');
  await page.getByRole('combobox', { name: 'Biểu thức lọc' }).fill('$.total');
  await page.keyboard.press('Enter');
  await expect(body(page)).toHaveText('3');
  expect(await save('Kết quả đang lọc…', 'báo cáo-loc.json', at('loc.json'))).toBe('3');
});

test('chữ ở bộ mã Windows-1258 đọc đúng tiếng Việt, đổi bộ mã được và app nhớ', async ({
  openApp,
  server,
}) => {
  const page = await openApp();
  await get(page, `${server.url}/legacy`);
  await expect(body(page)).toHaveText('Tiếng Việt: Số đỏ');
  await page.getByRole('button', { name: /Chữ thường · windows-1258/ }).click();
  await menuItem(page, 'Bộ mã chữ').click();
  await page.getByRole('menuitem', { name: 'windows-1252' }).click();
  await expect(body(page)).toHaveText('TiêìngViêòt: Sôì ðoÒ'.replace('ng', 'ng '));
  await page.keyboard.press('Escape');
  await page.keyboard.press('Meta+Enter');
  await expect(page.getByRole('button', { name: /windows-1252/ })).toBeVisible();
});

test('gửi lại khi đang mở ô tìm thì con trỏ ở yên ô địa chỉ, gọi ô nào thì ô đó nhận con trỏ', async ({
  openApp,
  server,
}) => {
  const page = await openApp();
  await get(page, `${server.url}/books`);
  await body(page).click();
  await page.keyboard.press('Meta+f');
  await page.keyboard.type('dế mèn');
  await page.keyboard.press('Meta+Alt+f');
  const filter = page.getByRole('combobox', { name: 'Biểu thức lọc' });
  await expect(filter).toBeFocused();
  await page.keyboard.type('$.items');
  await page.keyboard.press('Meta+f');
  await expect(page.getByRole('textbox', { name: 'Chữ cần tìm' })).toBeFocused();

  await address(page).click();
  await page.keyboard.press('End');
  await page.keyboard.type('?page=2');
  const before = server.received.length;
  await page.keyboard.press('Enter');
  await expect.poll(() => server.received.length).toBe(before + 1);
  await expect(page.getByRole('search', { name: 'Tìm trong body' }).getByRole('status')).toHaveText(
    /^\d+\/\d+$/,
  );
  await expect(address(page)).toBeFocused();
});

test('chỉ dùng bàn phím vẫn mở được link và làm việc với giá trị dưới con trỏ', async ({
  openApp,
  server,
}) => {
  const page = await openApp();
  await get(page, `${server.url}/links`);
  await body(page).focus();
  await page.keyboard.press('Meta+ArrowUp');
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('End');
  await page.keyboard.press('ArrowLeft');
  await page.keyboard.press('ArrowLeft');
  await expect(page.getByText('$.next', { exact: true })).toBeVisible();
  const actions = page.getByRole('button', { name: 'Làm gì với chỗ này' });
  await actions.focus();
  await page.keyboard.press('Enter');
  await expect(menuItem(page, 'Lưu vào biến…')).toBeVisible();
  await menuItem(page, 'Mở link thành request mới').focus();
  await page.keyboard.press('Enter');
  await expect(address(page)).toHaveText(`${server.url}/echo?page=2`);
});

test('giá trị không có đường dẫn thì chép và lưu được, còn việc cần đường dẫn không hiện ra', async ({
  openApp,
  server,
}) => {
  const page = await openApp();
  await get(page, `${server.url}/log.ndjson`);
  const check = async () => {
    await page.getByRole('button', { name: 'Làm gì với chỗ này' }).click();
    await expect(menuItem(page, 'Chép giá trị')).toBeVisible();
    await expect(menuItem(page, 'Lưu vào biến…')).toBeVisible();
    for (const name of [
      'Chép đường dẫn',
      'Lọc theo đường dẫn này',
      'Kiểm tra giá trị này',
      'Kiểm tra trường này luôn có',
    ]) {
      await expect(menuItem(page, name)).toBeHidden();
    }
    await page.keyboard.press('Escape');
  };
  await body(page).getByText('false').click();
  await check();
  await page.getByRole('button', { name: 'Lọc body' }).click();
  await page.keyboard.type('select(.ok) | .id');
  await page.keyboard.press('Enter');
  await expect(page.getByText('1 kết quả')).toBeVisible();
  await body(page).click();
  await check();
});

test('cửa sổ nhỏ mở cả ô lọc lẫn ô tìm thì không nút nào tràn ra ngoài và vẫn đọc được chữ', async ({
  openApp,
  server,
}) => {
  const page = await openApp();
  await page.setViewportSize({ width: 800, height: 540 });
  await get(page, `${server.url}/books`);
  await page.getByRole('button', { name: 'Tìm trong body' }).click();
  await page.getByRole('button', { name: 'Lọc body' }).click();
  await page.keyboard.type('$.items[*].id');
  await page.keyboard.press('Enter');
  const filter = page.getByRole('search', { name: 'Lọc body' });
  await expect(filter.getByRole('button', { name: 'Bỏ lọc' })).toBeVisible();
  const isWithin = await filter.evaluate((bar) => bar.scrollWidth <= bar.clientWidth);
  expect(isWithin).toBe(true);
  const shown = await page.getByRole('region', { name: 'Body của response' }).boundingBox();
  expect(shown?.height).toBeGreaterThan(80);
});
