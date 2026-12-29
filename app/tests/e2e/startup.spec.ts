import { execFile } from 'node:child_process';
import { rm, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import { promisify } from 'node:util';
import type { Page } from '@playwright/test';
import { expect, test } from './app';
import type { Bridge } from './bridge';

const run = promisify(execFile);

/**
 * A workspace that never finishes reading, like a sleeping network drive: the global variables file is a pipe
 * nobody writes to.
 */
async function stuckWorkspace(bridge: Bridge) {
  const path = join(bridge.folder, 'o-mang');
  const { id } = await bridge.call('workspace.create', { path, name: 'Ổ mạng' });
  await bridge.call('workspace.close', {}, id);
  const globals = join(path, 'globals.yaml');
  await rm(globals, { force: true });
  await run('mkfifo', [globals]);
  await bridge.call('state.set', { key: 'lastWorkspace', value: path, app: true });
  return { answer: () => writeFile(globals, 'variables: []\n') };
}

const boot = (page: Page) => page.locator('#boot');
const background = (page: Page) =>
  page.evaluate(() => getComputedStyle(document.documentElement).backgroundColor);

test('a long open shows the boot screen on the right dark background, says what is opening and offers a way out', async ({
  bridge,
  page,
  workspace,
}) => {
  test.skip(process.platform === 'win32', 'needs mkfifo');
  test.setTimeout(60_000);
  await bridge.call('settings.change', { change: { theme: 'dark' } });
  const stuck = await stuckWorkspace(bridge);
  await page.goto(bridge.url);
  await expect(boot(page)).toBeVisible();
  // On a long open the name has turned into the mark, and screen readers hear the name exactly once.
  await expect(boot(page).locator('[data-part="landed"]')).toHaveAttribute('display', 'inline');
  await expect(page.getByRole('img', { name: 'apivo' })).toHaveCount(1);
  await expect(page.getByRole('status').filter({ hasText: 'Opening o-mang…' })).toBeVisible();
  // Settings are read after the page runs, so the next load has the dark background from the first paint.
  await page.reload();
  await expect.poll(() => background(page)).toBe('rgb(38, 38, 38)');
  expect(await page.evaluate(() => document.documentElement.dataset.theme)).toBe('ember-dark');

  const leave = page.getByRole('button', { name: 'Open another workspace' });
  await leave.click({ timeout: 15_000 });
  await expect(boot(page)).toHaveCount(0);
  await page.getByRole('button', { name: /^Cửa hàng sách/ }).click();
  await expect(page.getByRole('contentinfo')).toBeVisible();
  const switcher = page.getByRole('button', { name: /^Switch workspace, / });
  await expect(switcher).toHaveAccessibleName('Switch workspace, Cửa hàng sách is open');

  // A late answer must not pull the user away from what they are doing.
  await stuck.answer();
  await page.waitForTimeout(500);
  await expect(switcher).toHaveAccessibleName('Switch workspace, Cửa hàng sách is open');
  expect(workspace.id).toBeTruthy();
});

test('a broken engine shows an error and can be retried', async ({ bridge, page, workspace }) => {
  await page.route('**/rpc', (route) => route.abort());
  await page.goto(bridge.url);
  await expect(page.getByText("The app couldn't start")).toBeVisible();
  await expect(boot(page)).toHaveCount(0);
  await page.unroute('**/rpc');
  await page.getByRole('button', { name: 'Try again' }).click();
  await expect(page.getByRole('contentinfo')).toBeVisible();
  expect(workspace.id).toBeTruthy();
});
