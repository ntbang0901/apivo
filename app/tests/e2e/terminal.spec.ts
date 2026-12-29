import type { Page } from '@playwright/test';
import { expect, test } from './app';

const area = (page: Page) => page.getByRole('region', { name: 'Terminal' });
const input = (page: Page) =>
  area(page).getByRole('textbox', { name: 'Type a command in the terminal' });
const screen = (page: Page) => area(page).locator('.xterm-rows');

async function openTerminal(page: Page): Promise<void> {
  await page.keyboard.press('Control+`');
  await expect(input(page)).toBeFocused();
}

async function enter(page: Page, line: string): Promise<void> {
  await page.keyboard.type(line);
  await page.keyboard.press('Enter');
}

test('run real commands in the workspace folder, still there after reload', async ({ openApp }) => {
  const page = await openApp();
  await openTerminal(page);
  await enter(page, 'echo "đang ở $(basename "$PWD"), $((40 + 2))"');
  await expect(screen(page)).toContainText('đang ở cua-hang-sach, 42');

  await page.reload();
  await expect(screen(page)).toContainText('đang ở cua-hang-sach, 42');
  await input(page).focus();
  await enter(page, 'echo vẫn là shell cũ: $((6 * 7))');
  await expect(screen(page)).toContainText('vẫn là shell cũ: 42');
});

test('the bundled s1post command works at once', async ({ openApp }) => {
  const page = await openApp();
  await openTerminal(page);
  await enter(page, 's1post --version');
  await expect(screen(page)).toContainText(/s1post \d+\.\d+\.\d+/);
});

test('several terminals side by side; closing one running a command asks first', async ({
  openApp,
}) => {
  const page = await openApp();
  await openTerminal(page);
  await enter(page, 'echo một-$((1 + 1))');
  await expect(screen(page)).toContainText('một-2');

  await page.getByRole('button', { name: 'New terminal' }).click();
  await expect(screen(page)).not.toContainText('một-2');
  await expect(input(page)).toBeFocused();
  await enter(page, "sh -c 'echo hai-$((2 + 2)); sleep 1000'");
  await expect(screen(page)).toContainText('hai-4');

  const tabs = page.getByRole('radiogroup', { name: 'Terminals' }).getByRole('radio');
  await expect(tabs).toHaveText(['sh', 'sh 2']);
  await tabs.first().click();
  await expect(screen(page)).toContainText('một-2');
  await tabs.last().click();

  await page.getByRole('button', { name: 'Close this terminal' }).click();
  const dialog = page.getByRole('dialog', { name: 'Stop the running command?' });
  await dialog.getByRole('button', { name: 'Cancel', exact: true }).click();
  await expect(tabs).toHaveCount(2);
  await page.getByRole('button', { name: 'Close this terminal' }).click();
  await dialog.getByRole('button', { name: 'Stop and close' }).click();
  await expect(screen(page)).toContainText('một-2');

  await input(page).focus();
  await enter(page, 'exit');
  await expect(area(page)).toHaveCount(0);
});

test('redrawing old screen content does not type for the user', async ({ openApp }) => {
  const page = await openApp();
  await openTerminal(page);
  // A program asks the cursor position, and the terminal answers by typing into the shell.
  await enter(page, "printf '\\033[6n'; echo hỏi-$((3 + 3))");
  await expect(screen(page)).toContainText('hỏi-6');
  // The shell reads the start of the answer as control keys and prints only the rest.
  await expect(screen(page)).toContainText(/;\d+R/);
  const answers = async () => (await screen(page).textContent())?.match(/;\d+R/g)?.length;
  await page.reload();
  await expect(screen(page)).toContainText('hỏi-6');
  await input(page).focus();
  await page.keyboard.press('Control+c');
  await enter(page, 'echo xong-$((4 + 4))');
  await expect(screen(page)).toContainText('xong-8');
  expect(await answers()).toBe(1);
});

test('right-clicking a word selects it for copying', async ({ openApp }) => {
  const page = await openApp();
  await openTerminal(page);
  await enter(page, 'clear; echo chanh-$((3 + 4))');
  await expect(screen(page)).toContainText('chanh-7');
  const menu = page.getByRole('menu');
  const copy = menu.getByRole('menuitem', { name: 'Copy' });
  const rightClick = (x: number, y: number) =>
    area(page).locator('.xterm-screen').click({ button: 'right', position: { x, y } });

  await rightClick(300, 120);
  await expect(copy).toBeDisabled();
  await page.keyboard.press('Escape');
  await expect(menu).toHaveCount(0);

  await rightClick(20, 8);
  await expect(copy).toBeEnabled();
});

test('the shortcut opens then closes, returning focus to where it was', async ({ openApp }) => {
  const page = await openApp();
  const button = page.getByRole('button', { name: 'Create collection' });
  await button.focus();
  await openTerminal(page);
  await page.keyboard.press('Control+`');
  await expect(area(page)).toHaveCount(0);
  await expect(button).toBeFocused();
});

test("find and clear the screen with the terminal's keys", async ({ openApp }) => {
  const page = await openApp();
  await openTerminal(page);
  await enter(page, 'echo cam; echo quýt-$((5 + 5)); echo bưởi');
  await expect(screen(page)).toContainText('quýt-10');
  await page.keyboard.press('Meta+f');
  const search = area(page).getByRole('searchbox', { name: 'Search the terminal' });
  await expect(search).toBeFocused();
  await page.keyboard.type('quýt-10');
  // Among the matches only the current one has a border.
  await expect(area(page).locator('.xterm-find-result-decoration[style*="outline"]')).toHaveCount(
    1,
  );
  await page.keyboard.press('Escape');
  await expect(input(page)).toBeFocused();
  // Inside the terminal Esc belongs to vim, less, fzf…
  await page.keyboard.press('Escape');
  await expect(input(page)).toBeFocused();
  await page.keyboard.press('Meta+k');
  await expect(screen(page)).not.toContainText('quýt-10');
  await expect(page.getByRole('dialog')).toHaveCount(0);
});
