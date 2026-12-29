import { type AddressInfo, createServer } from 'node:net';
import type { Page } from '@playwright/test';
import { expect, test } from './app';

/** Nhận kết nối rồi im lặng, nên lời chào TLS không bao giờ xong. */
async function silentMachine() {
  const server = createServer(() => {});
  await new Promise<void>((done) => server.listen(0, '127.0.0.1', done));
  const { port } = server.address() as AddressInfo;
  return { port, stop: () => server.close() };
}

async function send(page: Page, url: string) {
  await page.keyboard.press('Meta+t');
  await page.keyboard.type(url);
  await page.keyboard.press('Enter');
}

const address = (page: Page) => page.locator('[data-address]').filter({ visible: true });
const cancel = (page: Page) =>
  page.getByRole('button', { name: /^Cancel(?! request)/ }).filter({ visible: true });

test('chưa nối được thì nói là đang kết nối tới đâu, không nói là đã gửi', async ({ openApp }) => {
  const machine = await silentMachine();
  const page = await openApp();
  await send(page, `https://127.0.0.1:${machine.port}/v1/chat`);
  const status = page.getByRole('status').filter({ visible: true });
  await expect(status.getByText(`Connecting to 127.0.0.1:${machine.port}…`)).toBeVisible();
  await expect(page.getByText('Sent. Waiting for the server…')).toHaveCount(0);
  await expect(page.getByText(/check your VPN and firewall/i)).toBeVisible({ timeout: 8000 });
  await cancel(page).click();
  await expect(page.getByText('This send was canceled')).toBeVisible();
  machine.stop();
});

test('nối được rồi thì nói là đang chờ trả lời', async ({ openApp, server }) => {
  const page = await openApp();
  await send(page, `${server.url}/slow?ms=1500`);
  await expect(page.getByText('Sent. Waiting for the server…')).toBeVisible();
  await expect(page.getByText('200 OK').filter({ visible: true })).toBeVisible();
});

test('đồng hồ chạy mà ô địa chỉ và nút Hủy không đổi bề rộng', async ({ openApp, server }) => {
  const page = await openApp();
  await page.keyboard.press('Meta+t');
  await page.keyboard.type(`${server.url}/slow?ms=30000`);
  const before = await address(page).boundingBox();
  await page.keyboard.press('Enter');
  await expect(cancel(page)).toBeVisible();
  const widths = await page.evaluate(async () => {
    const seen = new Set<string>();
    const width = (selector: string) =>
      [...document.querySelectorAll(selector)]
        .map((one) => one.getBoundingClientRect().width)
        .filter((one) => one > 0)
        .map((one) => one.toFixed(2))
        .join();
    const button = () => {
      const all = [...document.querySelectorAll('button')];
      return all.find((one) => one.textContent?.startsWith('Cancel'))?.getBoundingClientRect()
        .width;
    };
    // Qua cả lúc tròn giây lẫn lúc từ một chữ số sang hai chữ số.
    const end = performance.now() + 12_500;
    while (performance.now() < end) {
      seen.add(`${width('[data-address]')} ${button()?.toFixed(2)}`);
      await new Promise((done) => setTimeout(done, 40));
    }
    return [...seen];
  });
  expect(widths).toHaveLength(1);
  await expect(cancel(page)).toContainText(/1\d s$/);
  // Trình duyệt làm tròn theo 1/64 px, nên hai lần đo có thể lệch chừng đó.
  expect((await address(page).boundingBox())?.width).toBeCloseTo(before?.width ?? 0, 1);
  await cancel(page).click();
});
