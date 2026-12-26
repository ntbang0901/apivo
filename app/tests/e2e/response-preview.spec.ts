import type { Page } from '@playwright/test';
import { expect, test } from './app';

const body = (page: Page) =>
  page.getByRole('textbox', { name: 'Body của response' }).filter({ visible: true });

/** `arrives`: response rất lớn thì nhận xong mới có mã trạng thái, và việc đó đúng là lâu. */
async function get(page: Page, url: string, arrives = 5000) {
  await page.keyboard.press('Meta+t');
  await expect(
    page.getByRole('combobox', { name: 'Địa chỉ' }).filter({ visible: true }),
  ).toBeFocused();
  await page.keyboard.type(url);
  await page.keyboard.press('Enter');
  const status = page.getByText('200 OK').filter({ visible: true });
  await expect(status).toBeVisible({ timeout: arrives });
}

test('CSV hiện thành bảng: xếp, lọc, cuộn tới dòng cuối và mở một ô', async ({
  openApp,
  server,
}) => {
  const page = await openApp();
  await get(page, `${server.url}/orders.csv?rows=100000`);
  const table = page.getByRole('grid', { name: 'Bảng' });
  await expect(table.getByRole('columnheader')).toHaveText(['mã', 'khách', 'tiền', 'trạng thái']);
  await expect(page.getByText('100.000 dòng')).toBeVisible();
  await expect(table.getByRole('gridcell', { name: 'Trần "Tí" Văn' }).first()).toBeVisible();

  await table.getByRole('button', { name: 'tiền' }).click();
  await table.getByRole('button', { name: 'tiền' }).click();
  await expect(table.getByRole('gridcell').nth(2)).toHaveText('899000');
  await expect(table.getByRole('columnheader', { name: 'tiền' })).toHaveAttribute(
    'aria-sort',
    'descending',
  );

  await page.getByRole('searchbox', { name: 'Lọc dòng' }).fill('DH99999');
  await expect(page.getByText('1 trong 100.000 dòng')).toBeVisible();
  await page.getByRole('searchbox', { name: 'Lọc dòng' }).fill('');
  await expect(page.getByText('100.000 dòng', { exact: true })).toBeVisible();
  await table.getByRole('button', { name: 'tiền' }).click();
  await table.getByRole('gridcell').first().click();
  await page.keyboard.press('End');
  await expect(table.getByRole('gridcell', { name: 'DH100000' })).toBeVisible();
  await page.keyboard.press('ArrowRight');
  await page.keyboard.press('Enter');
  await expect(page.getByRole('dialog', { name: 'khách' })).toContainText('🦗');
});

test('JSON có danh sách object xem được thành bảng', async ({ openApp, server }) => {
  const page = await openApp();
  await get(page, `${server.url}/books`);
  await page.getByRole('radio', { name: 'Xem trước' }).check();
  const table = page.getByRole('grid', { name: 'Bảng' });
  await expect(table.getByRole('columnheader', { name: 'author' })).toBeVisible();
  await table
    .getByRole('gridcell', { name: /Tô Hoài/ })
    .first()
    .dblclick();
  const dialog = page.getByRole('dialog', { name: 'author' });
  await expect(dialog.getByText('"Tô Hoài"')).toBeVisible();
});

test('server-sent events hiện thành danh sách, lọc theo loại và mở chi tiết', async ({
  openApp,
  server,
}) => {
  const page = await openApp();
  await get(page, `${server.url}/events`);
  const list = page.getByRole('listbox', { name: 'Các sự kiện' });
  await expect(list.getByRole('option')).toHaveCount(5);
  await list.getByRole('option', { name: /price/ }).click();
  const detail = page.getByRole('region', { name: 'Chi tiết sự kiện' });
  await expect(detail).toContainText('id: 3');
  await expect(detail).toContainText('Số đỏ');

  await page.getByRole('searchbox', { name: 'Tìm trong sự kiện' }).fill('chào');
  await expect(page.getByText('1 trong 5 sự kiện')).toBeVisible();
  await page.getByRole('radio', { name: 'Gốc' }).check();
  await expect(body(page)).toContainText('data: dòng hai');
});

test('ảnh SVG chỉ được vẽ, trang HTML không chạy được script', async ({ openApp, server }) => {
  const page = await openApp();
  await get(page, `${server.url}/logo.svg`);
  await expect(body(page)).toContainText('<circle');
  await page.getByRole('radio', { name: 'Xem trước' }).check();
  await expect(page.getByText('120 × 80 px')).toBeVisible();

  await get(page, `${server.url}/site`);
  await expect(body(page)).toContainText('    <li class="book">Số đỏ</li>');
  await page.getByRole('radio', { name: 'Xem trước' }).filter({ visible: true }).check();
  const frame = page.frameLocator('iframe[title="Trang mà server trả về"]');
  await expect(frame.getByRole('heading', { name: 'Cửa hàng sách' })).toBeVisible();
  expect(await page.evaluate(() => 'hacked' in window)).toBe(false);
});

test('nội dung không phải chữ hiện từng byte, MsgPack đọc được như JSON', async ({
  openApp,
  server,
}) => {
  const page = await openApp();
  await get(page, `${server.url}/bytes`);
  const bytes = page.getByRole('region', { name: 'Từng byte của body' });
  await expect(bytes).toContainText('00000000');
  await bytes.focus();
  await page.keyboard.press('End');
  await expect(bytes).toContainText('000ffff0');

  await get(page, `${server.url}/msgpack`);
  await expect(body(page)).toHaveText(/\{\s*"id": 42,\s*"ok": true\s*\}/);
});

test('response 30 MB vẫn cuộn, tìm được và gõ phím không trễ', async ({ openApp, server }) => {
  test.setTimeout(90_000);
  const page = await openApp();
  await get(page, `${server.url}/large?mb=30`, 30_000);
  await expect(body(page)).toContainText('"title": "Đơn hàng số 0"', { timeout: 20_000 });
  await expect(page.getByRole('button', { name: 'Vẫn tô màu' })).toBeVisible();

  await body(page).click();
  // Chữ còn đang đổ vào thì phím này chỉ đưa tới cuối phần đã có.
  await expect(async () => {
    await page.keyboard.press('Meta+ArrowDown');
    await expect(body(page)).toContainText('"cuối": "hết"', { timeout: 500 });
  }).toPass({ timeout: 20_000 });
  await page.keyboard.press('Meta+f');
  await page.keyboard.type('"id": 12345,');
  await expect(page.getByRole('search', { name: 'Tìm trong body' })).toContainText('1/1', {
    timeout: 20_000,
  });
  await expect(body(page)).toContainText('Đơn hàng số 12345');

  const input = page.getByRole('combobox', { name: 'Địa chỉ' }).filter({ visible: true });
  await input.click();
  await page.keyboard.press('Meta+ArrowRight');
  const longest = await page.evaluate(() => {
    const found = { longest: 0, last: performance.now() };
    Object.assign(window, { frames_: found });
    const tick = (now: number) => {
      found.longest = Math.max(found.longest, now - found.last);
      found.last = now;
      requestAnimationFrame(tick);
    };
    requestAnimationFrame(tick);
    return 0;
  });
  expect(longest).toBe(0);
  await page.keyboard.type('&q=gõ thử một đoạn khá dài', { delay: 20 });
  const stalled = await page.evaluate(
    () => (window as unknown as { frames_: { longest: number } }).frames_.longest,
  );
  expect(stalled).toBeLessThan(200);
});

test('bảng và sự kiện dùng được bằng bàn phím, CSV chỉ có tiêu đề nói rõ là chưa có dòng', async ({
  openApp,
  server,
}) => {
  const page = await openApp();
  await get(page, `${server.url}/orders.csv?rows=5000`);
  const grid = page.getByRole('grid', { name: 'Bảng' });
  await grid.focus();
  await page.keyboard.press('End');
  // Mở ngay khi trang chứa dòng cuối có thể chưa về.
  await page.keyboard.press('Enter');
  await expect(page.getByRole('dialog', { name: 'mã' }).getByText('DH5000')).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(grid).toBeFocused();
  await expect(page.getByRole('gridcell', { selected: true })).toHaveText('DH5000');
  // Không để test ghi đè bộ nhớ tạm của người đang dùng máy.
  const copied = await page.evaluateHandle(() => {
    const texts: string[] = [];
    navigator.clipboard.writeText = async (text) => void texts.push(text);
    return texts;
  });
  await page.keyboard.press('Meta+Shift+c');
  await expect.poll(() => copied.jsonValue()).toEqual([expect.stringMatching(/^DH5000\t/)]);

  await get(page, `${server.url}/events`);
  await page.getByRole('listbox', { name: 'Các sự kiện' }).filter({ visible: true }).focus();
  await page.keyboard.press('End');
  await expect(page.getByRole('region', { name: 'Chi tiết sự kiện' })).toContainText('[DONE]');
  await page.keyboard.press('Home');
  await expect(page.getByRole('region', { name: 'Chi tiết sự kiện' })).toContainText('Xin');

  await get(page, `${server.url}/empty.csv`);
  await expect(page.getByText('Bảng này chưa có dòng nào')).toBeVisible();
});
