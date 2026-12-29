import { execFileSync } from 'node:child_process';
import { existsSync } from 'node:fs';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import { expect, test } from './app';

async function openPage(page: Page): Promise<void> {
  await page.keyboard.press('ControlOrMeta+Shift+P');
  const search = page.getByRole('dialog', { name: 'Quick search' }).getByRole('combobox');
  await search.fill('> Use the apivo command');
  await page.keyboard.press('Enter');
  await expect(page.getByRole('heading', { name: 'Command line' })).toBeVisible();
}

test('install the apivo command and call it from outside the app, uninstalling removes it', async ({
  openApp,
  bridge,
}) => {
  const page = await openApp();
  await openPage(page);
  const command = join(bridge.folder, 'nha/.local/bin/apivo');
  await expect(page.getByText(/^Will be placed at/)).toContainText('nha/.local/bin/apivo');
  expect(existsSync(command)).toBe(false);

  await page.getByRole('button', { name: 'Install', exact: true }).click();
  await expect(page.getByText(/^Installed at/)).toBeVisible();
  expect(execFileSync(command, ['--version'], { encoding: 'utf8' })).toMatch(/^apivo \d+/);

  // The shell of this trial does not search that place, so the app offers the fix.
  await page.getByRole('button', { name: 'Type it in the terminal', exact: true }).click();
  const terminal = page.getByRole('region', { name: 'Terminal' }).locator('.xterm-rows');
  await expect(terminal).toContainText('.local/bin');

  await page.getByRole('button', { name: 'Remove', exact: true }).click();
  await expect(page.getByText(/^Will be placed at/)).toBeVisible();
  expect(existsSync(command)).toBe(false);
});
