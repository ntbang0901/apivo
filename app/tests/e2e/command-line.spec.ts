import { execFileSync } from 'node:child_process';
import { existsSync } from 'node:fs';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import { expect, test } from './app';

async function openPage(page: Page): Promise<void> {
  await page.keyboard.press('ControlOrMeta+Shift+P');
  const search = page.getByRole('dialog', { name: 'Tìm nhanh' }).getByRole('combobox');
  await search.fill('> s1post trong terminal');
  await page.keyboard.press('Enter');
  await expect(page.getByRole('heading', { name: 'Dòng lệnh' })).toBeVisible();
}

test('cài lệnh s1post rồi gọi được nó từ bên ngoài app, gỡ thì mất', async ({
  openApp,
  bridge,
}) => {
  const page = await openApp();
  await openPage(page);
  const command = join(bridge.folder, 'nha/.local/bin/s1post');
  await expect(page.getByText(/^Sẽ đặt ở/)).toContainText('nha/.local/bin/s1post');
  expect(existsSync(command)).toBe(false);

  await page.getByRole('button', { name: 'Cài', exact: true }).click();
  await expect(page.getByText(/^Đã cài ở/)).toBeVisible();
  expect(execFileSync(command, ['--version'], { encoding: 'utf8' })).toMatch(/^s1post \d+/);

  // Shell của lần thử này không tìm lệnh ở đó, nên app đưa sẵn cách sửa.
  await page.getByRole('button', { name: 'Gõ sẵn vào terminal', exact: true }).click();
  const terminal = page.getByRole('region', { name: 'Terminal' }).locator('.xterm-rows');
  await expect(terminal).toContainText('.local/bin');

  await page.getByRole('button', { name: 'Gỡ', exact: true }).click();
  await expect(page.getByText(/^Sẽ đặt ở/)).toBeVisible();
  expect(existsSync(command)).toBe(false);
});
