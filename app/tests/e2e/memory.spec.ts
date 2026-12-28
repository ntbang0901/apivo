import type { Page } from '@playwright/test';
import { expect, test } from './app';
import { type Gauge, gaugeOf } from './footprint';
import type { TestServer } from './server';

// Ghi vết giữ nội dung trang trong bộ nhớ của chính tiến trình đang đo.
test.use({ trace: 'off' });
test.skip(process.platform !== 'darwin', 'Số đo lấy bằng `footprint` của macOS');

const address = (page: Page) =>
  page.getByRole('combobox', { name: 'Địa chỉ' }).filter({ visible: true });
const body = (page: Page) =>
  page.getByRole('textbox', { name: 'Body của response' }).filter({ visible: true });

async function get(page: Page, url: string, shows: string) {
  await page.keyboard.press('Meta+t');
  await expect(address(page)).toBeFocused();
  await page.keyboard.type(url);
  await page.keyboard.press('Enter');
  await expect(body(page)).toContainText(shows, { timeout: 30_000 });
}

async function resend(page: Page, server: TestServer, shows: string) {
  const sent = server.received.length;
  await page.keyboard.press('Meta+Enter');
  await expect.poll(() => server.received.length).toBe(sent + 1);
  await expect(
    page.getByRole('button', { name: 'Gửi', exact: true }).filter({ visible: true }),
  ).toBeVisible({ timeout: 30_000 });
  await expect(body(page)).toContainText(shows, { timeout: 30_000 });
  // Phần chữ còn lại đổ vào khung sau khi phần đầu đã hiện.
  await page.waitForTimeout(1000);
}

/**
 * WebKit dò cả ngăn xếp cũ khi dọn rác nên có lúc giữ thêm một body vừa bỏ, làm việc tiếp là nó buông.
 * Thứ app thật sự giữ thì đo lại mấy lần vẫn còn.
 */
async function settled(page: Page, gauge: Gauge, limit: number): Promise<number> {
  let least = await gauge.kept();
  for (let tries = 0; tries < 3 && least >= limit; tries++) {
    await page.keyboard.press('Meta+k');
    await expect(page.getByRole('dialog')).toBeVisible();
    await page.keyboard.press('Escape');
    await expect(page.getByRole('dialog')).toHaveCount(0);
    least = Math.min(least, await gauge.kept());
  }
  return least;
}

const BIG = '"title": "Đơn hàng số 0"';

/** Gửi lại năm lần không được để thêm quá chừng này MB, mà năm bản body là hơn 150. */
const RESENT = 70;
/** Phần dư khi đóng hết tab: mã đã dịch và trang nhớ WebKit chưa trả. */
const CLOSED = 90;

// Ngưỡng tính bằng MB, rộng hơn số đo chừng 30 tới 50 MB: máy bận thì dọn rác và trả bộ nhớ tới trễ.
test('app giữ ít bộ nhớ: lúc trống, nhiều tab, gửi lại body lớn và đóng hết tab', async ({
  openApp,
  server,
}) => {
  test.setTimeout(120_000);
  const page = await openApp();
  await page.waitForTimeout(1000);
  const gauge = await gaugeOf(page);
  const empty = await gauge.kept();

  await get(page, `${server.url}/books`, 'Dế Mèn');
  const one = await gauge.kept();
  for (let tab = 2; tab <= 10; tab++) await get(page, `${server.url}/books?tab=${tab}`, 'Dế Mèn');
  const ten = await gauge.kept();
  // Mỗi tab mở một worker riêng thì riêng máy ảo của nó đã nặng hơn cả tab.
  expect(page.workers().length).toBeLessThanOrEqual(1);

  await get(page, `${server.url}/large?mb=5`, BIG);
  await page.waitForTimeout(1000);
  const large = await gauge.kept();
  for (let again = 0; again < 5; again++) await resend(page, server, BIG);
  const resent = await settled(page, gauge, large + RESENT);

  for (let tab = 0; tab < 11; tab++) await page.keyboard.press('Meta+w');
  await expect(body(page)).toHaveCount(0);
  await page.waitForTimeout(1000);
  const closed = await settled(page, gauge, one + CLOSED);

  const measured = { first: gauge.first, empty, one, ten, large, resent, closed };
  const report = Object.entries(measured).map(([name, value]) => `${name} ${value.toFixed(0)}`);
  process.stdout.write(`memory (MB): ${report.join(', ')}\n`);
  expect(empty, 'app trống').toBeLessThan(150);
  expect(ten, 'mười tab nhỏ').toBeLessThan(320);
  expect(resent - large, 'gửi lại năm lần body 5 MB chỉ được thêm cỡ một body').toBeLessThan(
    RESENT,
  );
  expect(closed - one, 'đóng hết tab so với lúc mới có một tab').toBeLessThan(CLOSED);
});
