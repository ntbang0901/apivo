import { type AddressInfo, createServer } from 'node:net';
import type { Page } from '@playwright/test';
import { expect, test } from './app';

/** Accepts then stays silent, so the TLS handshake never finishes. */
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

test('before connecting it says what it is connecting to, not that it was sent', async ({
  openApp,
}) => {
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

test('once connected it says it is waiting for an answer', async ({ openApp, server }) => {
  const page = await openApp();
  await send(page, `${server.url}/slow?ms=1500`);
  await expect(page.getByText('Sent. Waiting for the server…')).toBeVisible();
  await expect(page.getByText('200 OK').filter({ visible: true })).toBeVisible();
});

test('the clock runs while the address bar and Cancel button keep their width', async ({
  openApp,
  server,
}) => {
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
    // Passes both a whole second and the step from one digit to two.
    const end = performance.now() + 12_500;
    while (performance.now() < end) {
      seen.add(`${width('[data-address]')} ${button()?.toFixed(2)}`);
      await new Promise((done) => setTimeout(done, 40));
    }
    return [...seen];
  });
  expect(widths).toHaveLength(1);
  await expect(cancel(page)).toContainText(/1\d s$/);
  // The browser rounds to 1/64 px, so two measurements can differ by that.
  expect((await address(page).boundingBox())?.width).toBeCloseTo(before?.width ?? 0, 1);
  await cancel(page).click();
});
