import { execFile } from 'node:child_process';
import { writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import type { Page } from '@playwright/test';
import { expect, test } from './app';
import { type Bridge, commandLine } from './bridge';

const script = (...exec: string[]) => [{ listen: 'test', script: { exec } }];

/** Runs a collection from the command line then opens the HTML report as a user double-clicking the file. */
async function openReport(page: Page, { folder }: Bridge, item: unknown[], flags: string[] = []) {
  const info = {
    name: 'Cửa hàng',
    schema: 'https://schema.getpostman.com/json/collection/v2.1.0/collection.json',
  };
  await writeFile(join(folder, 'cua-hang.json'), JSON.stringify({ info, item }));
  // The fake server runs in the test process, so the command line must not be awaited blocking.
  const { code, stderr } = await new Promise<{ code: unknown; stderr: string }>((done) => {
    execFile(
      commandLine,
      ['run', 'cua-hang.json', '--report', 'html=bao-cao.html', ...flags],
      { cwd: folder, env: { ...process.env, HOME: join(folder, 'nha') } },
      (error, _, stderr) => done({ code: error?.code ?? 0, stderr }),
    );
  });
  // A failed test exits with code 1, and the report is still written.
  expect([0, 1], stderr).toContain(code);
  await page.goto(pathToFileURL(join(folder, 'bao-cao.html')).href);
}

test('the HTML report filters by result, iteration and text, and shows both directions when opened', async ({
  page,
  bridge,
  server,
}) => {
  await openReport(
    page,
    bridge,
    [
      {
        name: 'Danh sách sách',
        request: { method: 'GET', url: `${server.url}/books` },
        event: script(
          "pm.test('Có sách', () => pm.expect(pm.response.json().total).to.be.above(0));",
        ),
      },
      {
        name: 'Đặt hàng',
        request: {
          method: 'POST',
          url: `${server.url}/error`,
          body: { mode: 'raw', raw: '{"id":7}' },
        },
        event: script("pm.test('Đặt được', () => pm.response.to.have.status(201));"),
      },
    ],
    ['-n', '2'],
  );
  const rows = page.getByRole('main').locator('details');
  await expect(rows).toHaveCount(4);
  await expect(page.getByRole('button', { name: /^Show more/ })).toBeHidden();

  await page.getByRole('button', { name: 'Failed 2', exact: true }).click();
  await expect(rows).toHaveCount(2);
  await expect(rows.first()).toContainText('Đặt hàng');

  await page.getByLabel('Iteration').selectOption('2');
  await expect(rows).toHaveCount(1);
  await expect(rows).toContainText('iteration 2');

  await rows.locator('summary').click();
  await expect(rows).toContainText('{ "id": 7 }', { useInnerText: false });
  await expect(rows).toContainText('Hết hàng');

  await page.getByRole('searchbox', { name: 'Search' }).fill('có sách');
  await expect(rows).toHaveCount(0);
  await expect(page.getByRole('status')).toHaveText('No requests match the filters.');
  await page.getByRole('button', { name: /^All/ }).click();
  await expect(rows).toHaveCount(1);
  await expect(rows).toContainText('Danh sách sách');
});

test('a long HTML report reveals gradually, and the show more button disappears at the end', async ({
  page,
  bridge,
  server,
}) => {
  const item = [{ name: 'Đăng nhập', request: { method: 'GET', url: `${server.url}/login` } }];
  await openReport(page, bridge, item, ['-n', '203']);
  const rows = page.getByRole('main').locator('details');
  await expect(rows).toHaveCount(200);
  await page.getByRole('button', { name: 'Show more (3 remaining)' }).click();
  await expect(rows).toHaveCount(203);
  await expect(page.getByRole('button', { name: /^Show more/ })).toBeHidden();
});
