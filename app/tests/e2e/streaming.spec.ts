import { join } from 'node:path';
import type { Page } from '@playwright/test';
import { blankCollection, blankRequest } from '../../src/state/blank';
import { expect, test } from './app';

const events = (page: Page) => page.getByRole('listbox', { name: 'Các sự kiện' });
const address = (page: Page) => page.getByRole('combobox', { name: 'Địa chỉ' });

async function sendNew(page: Page, url: string) {
  await page.keyboard.press('Meta+t');
  await expect(address(page)).toBeFocused();
  await page.keyboard.insertText(url);
  await page.keyboard.press('Meta+Enter');
}

test('sự kiện hiện ngay khi về, lọc và mở được, dừng thì script vẫn chạy trên phần đã nhận', async ({
  openApp,
  server,
  workspace,
}) => {
  const afterResponse =
    "pm.test('đã nhận tin đầu', () => pm.expect(pm.response.text()).to.include('tin số 1'));";
  const shop = await workspace.add({ kind: 'collection', ...blankCollection('Cửa hàng') });
  const request = blankRequest({
    name: 'Giá sách',
    url: `${server.url}/su-kien`,
    scripts: { beforeRequest: '', afterResponse },
  });
  await workspace.add({ kind: 'request', ...request }, { parent: shop });
  const page = await openApp();
  await page.getByRole('treeitem', { name: /Cửa hàng/ }).click();
  await page.getByRole('treeitem', { name: /Giá sách/ }).dblclick();
  await page.keyboard.press('Meta+Enter');

  await expect(page.getByText('Đang nhận', { exact: true })).toBeVisible();
  await expect(events(page).getByRole('option').first()).toContainText('tin số 1');

  await page.getByRole('combobox', { name: 'Loại sự kiện' }).click();
  await page.getByRole('option', { name: /^giá/ }).click();
  await events(page).getByRole('option').first().click();
  const detail = page.getByRole('region', { name: 'Chi tiết sự kiện' });
  await expect(detail).toContainText('45003');
  const rows = await events(page).getByRole('option').count();
  await expect.poll(() => events(page).getByRole('option').count()).toBeGreaterThan(rows);

  await page.getByRole('button', { name: /^Dừng nhận/ }).click();
  await expect(page.getByText(/^Bạn đã dừng nhận ở/)).toBeVisible();
  // Đang lọc và xem gì thì nhận xong vẫn còn đó.
  await expect(detail).toContainText('45003');
  await page.getByRole('tab', { name: 'Kết quả test 1/1' }).click();
  await expect(page.getByText('đã nhận tin đầu')).toBeVisible();

  const sends = await workspace.call('history.list', {});
  const opened = await workspace.call('history.open', { id: sends[0]?.id ?? 0 });
  expect(opened.report.response?.cut?.by).toBe('stopped');
  expect(opened.bodySaved).toBe(true);
});

test('log từng dòng hiện dần, đóng tab khi đang nhận thì kết nối đóng theo', async ({
  openApp,
  server,
}) => {
  const page = await openApp();
  await sendNew(page, `${server.url}/nhat-ky`);
  const log = page.getByRole('textbox', { name: 'Body đang nhận' });
  await expect(log).toContainText('"dong":1,');
  await expect(log).toContainText('"dong":4,');

  await page.keyboard.press('Meta+w');
  // Đóng tab chưa lưu hỏi trước, chọn bỏ.
  const discard = page.getByRole('button', { name: 'Không lưu' });
  if (await discard.isVisible()) await discard.click();
  await expect(log).toHaveCount(0);
  await sendNew(page, `${server.url}/echo`);
  await expect(page.getByText('200 OK')).toBeVisible();
});

test('nhận xong vẫn ở đúng mục, cách xem và chỗ đang đọc', async ({ openApp, server }) => {
  const page = await openApp();
  const stop = page.getByRole('button', { name: /^Dừng nhận/ });
  const stopped = page.getByText(/^Bạn đã dừng nhận ở/);
  await sendNew(page, `${server.url}/su-kien`);
  await expect(events(page)).toContainText('tin số 19', { timeout: 15_000 });
  await stop.click();
  await expect(stopped).toBeVisible();
  await expect(events(page)).toContainText('tin số 19');
  await expect(events(page).getByRole('option').last()).toBeInViewport();

  await page.getByRole('button', { name: 'Server-Sent Events' }).click();
  await page.getByRole('menuitem', { name: 'Gốc', exact: true }).click();
  await page.keyboard.press('Meta+Enter');
  const text = page.getByRole('textbox', { name: 'Body đang nhận' });
  // Nhận chưa đủ lâu để kịp đọc thì khung response mở từ đầu.
  await expect(text).toContainText('tin số 19', { timeout: 15_000 });
  await expect(text).toHaveCSS('font-family', /mono/i);
  await stop.click();
  await expect(stopped).toBeVisible();
  await expect(page.getByRole('textbox', { name: 'Body của response' })).toContainText('tin số 19');
  const fromEnd = () =>
    page.getByRole('textbox', { name: 'Body của response' }).evaluate((body) => {
      const { scrollHeight, scrollTop, clientHeight } = body.closest('.cm-scroller') as Element;
      return scrollHeight - scrollTop - clientHeight;
    });
  await expect.poll(fromEnd).toBeLessThan(30);

  await page.keyboard.press('Meta+Enter');
  await expect(text).toBeVisible();
  const headers = page.getByRole('tablist', { name: 'Các mục của response' }).getByRole('tab', {
    name: /^Headers/,
  });
  await headers.click();
  await stop.click();
  await expect(stopped).toBeVisible();
  await expect(headers).toHaveAttribute('aria-selected', 'true');
});

test('khung bị thu lại lúc đang nhận thì vẫn đi theo sự kiện mới nhất', async ({
  openApp,
  server,
}) => {
  const page = await openApp();
  await page.setViewportSize({ width: 1440, height: 900 });
  await sendNew(page, `${server.url}/su-kien`);
  await page.getByRole('contentinfo').getByRole('button', { name: 'Khung phải' }).click();
  await expect(events(page)).toContainText('tin số 10');
  await page.setViewportSize({ width: 880, height: 640 });
  await expect(events(page)).toContainText('tin số 19');
  const fromEnd = () =>
    events(page).evaluate((list) => list.scrollHeight - list.scrollTop - list.clientHeight);
  await expect.poll(fromEnd).toBeLessThan(30);
});

test('tải lại trang hay đóng tab trước khi có header thì không để kết nối chạy mãi', async ({
  openApp,
  server,
}) => {
  const page = await openApp();
  await sendNew(page, `${server.url}/su-kien`);
  await expect(events(page).getByRole('option').first()).toBeVisible();
  expect([...server.open]).toEqual(['/su-kien']);
  await openApp();
  await expect.poll(() => [...server.open]).toEqual([]);

  await sendNew(page, `${server.url}/su-kien-tre`);
  await expect.poll(() => [...server.open]).toEqual(['/su-kien-tre']);
  await page.keyboard.press('Meta+w');
  await expect(page.getByRole('tab', { name: /su-kien-tre/ })).toHaveCount(0);
  await expect.poll(() => [...server.open], { timeout: 10_000 }).toEqual([]);
});

test('response bắt đầu về lúc đang ở workspace khác thì quay lại vẫn thấy và dừng nhận được', async ({
  openApp,
  server,
  bridge,
}) => {
  const other = { path: join(bridge.folder, 'rieng'), name: 'Việc riêng' };
  await bridge.call('workspace.create', other);
  const page = await openApp();
  const switcher = page.getByRole('button', { name: /^Đổi workspace, đang mở/ });
  const here = (await switcher.getAttribute('aria-label'))?.replace(/^.*đang mở /, '') ?? '';
  const goTo = async (name: string) => {
    await switcher.click();
    await page.getByRole('combobox', { name: 'Tìm workspace' }).fill(name);
    await page.keyboard.press('Enter');
    await expect(switcher).toHaveAccessibleName(`Đổi workspace, đang mở ${name}`);
  };
  await sendNew(page, `${server.url}/mot-tin-tre`);
  await expect.poll(() => [...server.open]).toEqual(['/mot-tin-tre']);
  await goTo(other.name);
  // Server chỉ gửi một tin rồi im, nên quay lại không có tin nào tới để vẽ lại.
  await page.waitForTimeout(2500);
  await goTo(here);
  await expect(events(page).getByRole('option')).toHaveCount(1);
  await page.getByRole('button', { name: /^Dừng nhận/ }).click();
  await expect(page.getByText(/^Bạn đã dừng nhận ở/)).toBeVisible();
  await expect(events(page).getByRole('option')).toHaveCount(1);
});
