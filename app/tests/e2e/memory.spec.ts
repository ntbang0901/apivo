import type { Page } from '@playwright/test';
import { expect, test } from './app';
import { type Gauge, gaugeOf } from './footprint';
import type { TestServer } from './server';

// Tracing keeps the page content in the memory of the very process being measured.
test.use({ trace: 'off' });
test.skip(process.platform !== 'darwin', 'measured with `footprint`, which only macOS has');

const address = (page: Page) =>
  page.getByRole('combobox', { name: 'URL' }).filter({ visible: true });
const body = (page: Page) =>
  page.getByRole('textbox', { name: 'Response body' }).filter({ visible: true });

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
    page.getByRole('button', { name: 'Send', exact: true }).filter({ visible: true }),
  ).toBeVisible({ timeout: 30_000 });
  await expect(body(page)).toContainText(shows, { timeout: 30_000 });
  // The rest of the text pours into the pane after the first part is shown.
  await page.waitForTimeout(1000);
}

/**
 * WebKit sometimes holds one released body although nothing refers to it. `work` is what the user does next,
 * which usually lets it go. If it still has not, exactly that part is subtracted: what the app holds is
 * always referenced.
 */
async function settled(gauge: Gauge, limit: number, work: () => Promise<void>): Promise<number> {
  let last = await gauge.kept();
  for (let tries = 0; tries < 3 && last >= limit; tries++) {
    await work();
    last = await gauge.kept();
  }
  return last < limit ? last : last - (await gauge.stranded());
}

const BIG = '"title": "Đơn hàng số 0"';

const EMPTY = 150;
/**
 * Sending five more times must not add more than this many MB, while five copies of the body are over 150.
 */
const RESENT = 70;
/** What is left after closing every tab: compiled code and pages WebKit has not returned. */
const CLOSED = 90;

// Limits are in MB, about 30 to 50 MB above the measured figures: a busy machine collects garbage and returns
// memory late.
test('the app holds little memory: empty, many tabs, sending a large body again and closing every tab', async ({
  openApp,
  server,
}) => {
  test.setTimeout(120_000);
  const page = await openApp();
  await page.waitForTimeout(1000);
  const gauge = await gaugeOf(page);
  // The large block held to find the process is sometimes not released yet either.
  const empty = await settled(gauge, EMPTY, async () => {
    await page.keyboard.press('Meta+t');
    await expect(address(page)).toBeFocused();
    await page.keyboard.press('Meta+w');
    await expect(address(page)).toHaveCount(0);
  });

  await get(page, `${server.url}/books`, 'Dế Mèn');
  const one = await gauge.kept();
  for (let tab = 2; tab <= 10; tab++) await get(page, `${server.url}/books?tab=${tab}`, 'Dế Mèn');
  const ten = await gauge.kept();
  // A worker per tab would make its virtual machine alone heavier than the whole tab.
  expect(page.workers().length).toBeLessThanOrEqual(1);

  await get(page, `${server.url}/large?mb=5`, BIG);
  await page.waitForTimeout(1000);
  const large = await gauge.kept();
  for (let again = 0; again < 5; again++) await resend(page, server, BIG);
  const resent = await settled(gauge, large + RESENT, () => resend(page, server, BIG));

  for (let tab = 0; tab < 11; tab++) await page.keyboard.press('Meta+w');
  await expect(body(page)).toHaveCount(0);
  await page.waitForTimeout(1000);
  const closed = await settled(gauge, one + CLOSED, async () => {
    await get(page, `${server.url}/books`, 'Dế Mèn');
    await page.keyboard.press('Meta+w');
    await expect(body(page)).toHaveCount(0);
  });

  const measured = { first: gauge.first, empty, one, ten, large, resent, closed };
  const report = Object.entries(measured).map(([name, value]) => `${name} ${value.toFixed(0)}`);
  process.stdout.write(`memory (MB): ${report.join(', ')}\n`);
  expect(empty, 'empty app').toBeLessThan(EMPTY);
  expect(ten, 'ten small tabs').toBeLessThan(320);
  expect(resent - large, 'resending a 5 MB body five times adds at most one body').toBeLessThan(
    RESENT,
  );
  expect(closed - one, 'all tabs closed compared with one tab').toBeLessThan(CLOSED);
});
