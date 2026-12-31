import { writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import type { Locator, Page } from '@playwright/test';
import { a11yProblems, focusStop } from './a11yRules';
import { expect, type TestWorkspace, test } from './app';
import { NEW, OLD } from './specSteps';

/** A collection with one place to decide, several changes and an operation that is gone. */
async function changedShop(workspace: TestWorkspace): Promise<void> {
  const file = join(workspace.path, 'api.yaml');
  const older =
    "  /older:\n    get: { summary: Older thing, operationId: older, responses: { '200': { description: ok } } }\n";
  await writeFile(file, `${OLD}${older}`);
  const plan = await workspace.call('import.read', {
    id: 'run',
    sources: [{ type: 'path', path: file }],
  });
  await workspace.call('import.apply', {
    id: 'run',
    choices: [
      {
        file: plan.files[0]?.id ?? '',
        collections: ['add'],
        environments: [],
        requests: false,
        globals: 'skip',
      },
    ],
  });
  const { nodes } = await workspace.call('workspace.tree', {});
  const mine = Object.values(nodes).find((node) => node?.name === 'Older thing');
  const { doc } = await workspace.call('item.read', { id: mine?.id ?? '' });
  await workspace.call('item.save', {
    id: mine?.id ?? '',
    doc: { ...doc, url: '{{baseUrl}}/mine' } as never,
  });
  await writeFile(file, `${NEW}${older.replace('/older', '/oldest')}`);
}

/** Presses Tab until this is focused. */
async function tabTo(page: Page, target: Locator): Promise<void> {
  for (let at = 0; at < 60; at++) {
    if (await target.evaluate((node) => node === document.activeElement)) return;
    await page.keyboard.press('Tab');
  }
  await expect(target).toBeFocused();
}

async function readable(page: Page, what: string): Promise<void> {
  for (const colorScheme of ['light', 'dark'] as const) {
    await page.emulateMedia({ colorScheme });
    for (const width of [1440, 900]) {
      await page.setViewportSize({ width, height: 800 });
      await expect.poll(() => a11yProblems(page), `${what} ${colorScheme} ${width}`).toEqual([]);
    }
  }
}

test('the differences are gone through and applied by keyboard', async ({ openApp, workspace }) => {
  await changedShop(workspace);
  const page = await openApp();
  await page.getByRole('treeitem', { name: /Shop/ }).dblclick();
  await expect(page.getByText('The specification changed.')).toBeVisible();
  await page.keyboard.press('Meta+k');
  await page.keyboard.type('Compare the open collection');
  await page.keyboard.press('Enter');
  const dialog = page.getByRole('dialog', { name: 'Differences with the specification' });
  const rows = dialog.locator('[data-change]');
  await expect(rows.first()).toBeVisible();
  await readable(page, 'the differences');

  await tabTo(page, rows.first());
  expect(await focusStop(page)).toMatchObject({ isVisible: true });
  await page.keyboard.press('ArrowDown');
  await expect(rows.nth(1)).toBeFocused();
  await expect(rows.nth(1)).toHaveAttribute('aria-current', 'true');
  await page.keyboard.press('ArrowUp');
  await expect(rows.first()).toBeFocused();

  await tabTo(page, dialog.getByRole('radio', { name: 'Keep mine' }));
  await page.keyboard.press('ArrowRight');
  await expect(dialog.getByRole('radio', { name: 'Use the specification' })).toBeChecked();
  await tabTo(page, dialog.getByRole('button', { name: /^Apply / }));
  await page.keyboard.press('Enter');
  await expect(dialog).toBeHidden();
  await expect(page.getByText(/^Updated /)).toBeVisible();
});

test.describe('in Vietnamese', () => {
  test.use({ language: 'vi', locale: 'vi-VN' });

  test('the differences and the Send menu stay readable', async ({ openApp, workspace }) => {
    await changedShop(workspace);
    const page = await openApp();
    await page.getByRole('treeitem', { name: /Shop/ }).click({ button: 'right' });
    await page.getByRole('menuitem', { name: 'So với specification…' }).click();
    const dialog = page.getByRole('dialog', { name: 'Chỗ khác so với specification' });
    await expect(dialog.locator('[data-change]').first()).toBeVisible();
    await readable(page, 'the differences');
    await page.keyboard.press('Escape');
    await expect(dialog).toBeHidden();

    await page.getByRole('treeitem', { name: /Shop/ }).click();
    await page.getByRole('treeitem', { name: /Older thing/ }).click();
    await page.getByRole('button', { name: 'Cách gửi khác' }).click();
    await expect(page.getByRole('menuitem')).toHaveCount(6);
    await readable(page, 'the Send menu');
  });
});
