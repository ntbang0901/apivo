import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import { expect, test } from './app';
import { fillSample } from './sample';

const themes = join(import.meta.dirname, '../../src/styles/themes');
const theme = (id: string) => JSON.parse(readFileSync(join(themes, `${id}.json`), 'utf8'));

const worn = (page: Page) => page.locator('html');
const wears = (page: Page, id: string) => expect(worn(page)).toHaveAttribute('data-theme', id);
/** The CSS variables in effect on the page. */
const color = (page: Page, name: string) =>
  page.evaluate(
    (name) => getComputedStyle(document.documentElement).getPropertyValue(`--${name}`).trim(),
    name,
  );
const card = (page: Page, name: string) => page.getByRole('radio', { name, exact: true });

async function openThemes(page: Page): Promise<void> {
  await page.keyboard.press('Meta+Comma');
  await page.getByRole('button', { name: 'Theme', exact: true }).click();
  await expect(page.getByRole('heading', { name: 'Theme', exact: true })).toBeVisible();
}

test('hovering previews the whole app, leaving restores, only clicking changes, kept after reopening', async ({
  openApp,
}) => {
  const page = await openApp();
  await openThemes(page);
  await wears(page, 'ember-light');
  await page.getByRole('radio', { name: 'Single theme' }).click();

  await card(page, 'Dracula').hover();
  await wears(page, 'dracula');
  expect(await color(page, 'surface')).toBe(theme('dracula').colors.surface);
  await page.getByRole('heading', { name: 'Theme', exact: true }).hover();
  await wears(page, 'ember-light');

  await card(page, 'Nord').click();
  await page.getByRole('heading', { name: 'Theme', exact: true }).hover();
  await wears(page, 'nord');
  await expect(card(page, 'Nord')).toBeChecked();

  await openApp();
  await wears(page, 'nord');
});

test('following the machine each side has a theme, applied as soon as the machine switches', async ({
  openApp,
}) => {
  const page = await openApp();
  await openThemes(page);
  await card(page, 'Alucard').click();
  await card(page, 'Indigo Cloth').click();
  await page.getByRole('heading', { name: 'Theme', exact: true }).hover();
  await wears(page, 'alucard');

  await page.emulateMedia({ colorScheme: 'dark' });
  await wears(page, 'indigo-cloth');
  await expect(
    page.getByText('Your system is in dark mode, so the app is using Indigo Cloth.'),
  ).toBeVisible();
  await page.emulateMedia({ colorScheme: 'light' });
  await wears(page, 'alucard');

  await page.getByRole('radio', { name: 'Single theme' }).click();
  await page.emulateMedia({ colorScheme: 'dark' });
  await wears(page, 'alucard');
});

test('reopening does not flash another theme, even with a slow engine', async ({
  openApp,
  bridge,
  page,
}) => {
  await bridge.call('settings.change', { change: { theme: 'dark', fixedTheme: 'dracula' } });
  await openApp();
  await wears(page, 'dracula');

  await page.addInitScript(() => {
    const seen: (string | undefined)[] = [];
    Object.assign(window, { seenThemes: seen });
    new MutationObserver(() => seen.push(document.documentElement.dataset.theme)).observe(
      document,
      { attributes: true, subtree: true, attributeFilter: ['data-theme'] },
    );
  });
  let release = () => {};
  const held = new Promise<void>((done) => {
    release = done;
  });
  await page.route('**/rpc', async (route) => {
    await held;
    await route.continue();
  });
  await page.reload();
  // The engine has answered nothing and the page already wears the right theme.
  await wears(page, 'dracula');
  await expect(page.locator('body')).toHaveCSS('background-color', 'rgb(33, 34, 44)');
  release();
  await page.getByRole('contentinfo').waitFor();
  const seen = await page.evaluate(
    () => (window as unknown as { seenThemes: string[] }).seenThemes,
  );
  expect(new Set(seen)).toEqual(new Set(['dracula']));
});

test('two windows changing theme at once', async ({ openApp, bridge, context }) => {
  const page = await openApp();
  const other = await context.newPage();
  await other.goto(bridge.url);
  await other.getByRole('contentinfo').waitFor();

  await openThemes(page);
  await page.getByRole('radio', { name: 'Single theme' }).click();
  await card(page, 'Neon Charcoal').click();
  await wears(other, 'neon-charcoal');
  await page.getByRole('radio', { name: 'Match system' }).click();
  await wears(other, 'ember-light');
});

test('typing a theme name in the palette shows it, Enter uses it, Esc cancels', async ({
  openApp,
  bridge,
}) => {
  const page = await openApp();
  const search = page.getByRole('combobox', {
    name: 'Search requests, environments, commands, settings',
  });

  await page.keyboard.press('Meta+k');
  await search.fill('solarized light');
  await wears(page, 'solarized-light');
  await page.keyboard.press('Escape');
  await wears(page, 'ember-light');

  await page.keyboard.press('Meta+k');
  await search.fill('morning mist');
  await page.keyboard.press('Enter');
  await wears(page, 'morning-mist');
  await expect.poll(async () => (await bridge.call('settings.get')).dayTheme).toBe('morning-mist');

  // A dark theme while the machine is light: usable at once, saying it stopped following the machine.
  await page.keyboard.press('Meta+k');
  await search.fill('theme dracula');
  await page.keyboard.press('Enter');
  await wears(page, 'dracula');
  await expect(page.getByText('Using Dracula day and night')).toBeVisible();
  await page.getByRole('button', { name: 'Match system again' }).click();
  await wears(page, 'morning-mist');
});

test('walk the grid by keyboard; only Enter changes', async ({ openApp }) => {
  const page = await openApp();
  await openThemes(page);
  await page.getByRole('radio', { name: 'Single theme' }).click();
  await card(page, 'Ember Light').focus();
  const names = ['Ember Dark', 'High Contrast Light', 'High Contrast Dark'];
  for (const name of names) {
    await page.keyboard.press('ArrowRight');
    await expect(card(page, name)).toBeFocused();
  }
  await wears(page, 'high-contrast-dark');
  await page.keyboard.press('End');
  await expect(card(page, 'Indigo Cloth')).toBeFocused();
  await page.keyboard.press('Home');
  await page.keyboard.press('ArrowDown');
  await expect(card(page, 'Ember Light')).not.toBeFocused();
  await page.keyboard.press('ArrowUp');
  await expect(card(page, 'Ember Light')).toBeFocused();
  await expect(card(page, 'Ember Light')).toBeChecked();

  await page.keyboard.press('ArrowLeft');
  await page.keyboard.press('Enter');
  await expect(card(page, 'Indigo Cloth')).toBeChecked();
  await page.keyboard.press('Tab');
  await wears(page, 'indigo-cloth');
});

test('the workspace color beats the theme; leaving it returns the theme color', async ({
  openApp,
  workspace,
  server,
  bridge,
}) => {
  await fillSample(workspace, server.url);
  await bridge.call('settings.change', { change: { theme: 'dark', fixedTheme: 'dracula' } });
  const page = await openApp();
  await wears(page, 'dracula');
  const own = theme('dracula').colors['accent-fill'];
  expect(await color(page, 'accent-fill')).toBe(own);

  await workspace.call('workspace.setLook', {
    look: { accent: '#0f7f80', tint: 'soft' },
    shared: false,
  });
  await expect.poll(() => color(page, 'accent-fill')).not.toBe(own);
  await openThemes(page);
  await card(page, 'Ember Dark').click();
  await page.getByRole('heading', { name: 'Theme', exact: true }).hover();
  await wears(page, 'ember-dark');
  expect(await color(page, 'accent-fill')).not.toBe(theme('ember-dark').colors['accent-fill']);
  expect(await color(page, 'accent-fill')).toBe(await color(page, 'accent'));

  await workspace.call('workspace.setLook', { look: null, shared: false });
  await expect
    .poll(() => color(page, 'accent-fill'))
    .toBe(theme('ember-dark').colors['accent-fill']);
});

test("with the system's increased contrast borders darken in the theme's colors", async ({
  openApp,
  bridge,
}) => {
  await bridge.call('settings.change', { change: { theme: 'light', fixedTheme: 'alucard' } });
  const page = await openApp();
  await wears(page, 'alucard');
  const { colors, moreContrast } = theme('alucard');
  expect(await color(page, 'border')).toBe(colors.border);
  await page.emulateMedia({ contrast: 'more' });
  expect(await color(page, 'border')).toBe(moreContrast.border);
});

test('choosing a theme from the palette does not flash the old one, and focus back on the grid does not change it again', async ({
  openApp,
}) => {
  const page = await openApp();
  await openThemes(page);
  await page.getByRole('radio', { name: 'Single theme' }).click();
  await card(page, 'Ember Light').focus();
  await page.keyboard.press('ArrowRight');
  await page.keyboard.press('Enter');
  await expect(card(page, 'Ember Dark')).toBeChecked();

  await page.keyboard.press('Meta+k');
  const search = page.getByRole('combobox', {
    name: 'Search requests, environments, commands, settings',
  });
  await expect(search).toBeFocused();
  await search.fill('dracula');
  await wears(page, 'dracula');
  const seen = await page.evaluateHandle(() => {
    const names: (string | undefined)[] = [];
    new MutationObserver(() => names.push(document.documentElement.dataset.theme)).observe(
      document.documentElement,
      { attributes: true, attributeFilter: ['data-theme'] },
    );
    return names;
  });
  await page.keyboard.press('Enter');
  await expect(card(page, 'Dracula')).toBeChecked();
  await expect(card(page, 'Ember Dark')).toBeFocused();
  await wears(page, 'dracula');
  expect((await seen.jsonValue()).filter((name) => name !== 'dracula')).toEqual([]);
});

test('chosen by key with the mouse still on a card, a machine light or dark change still applies', async ({
  openApp,
}) => {
  const page = await openApp();
  await openThemes(page);
  await card(page, 'Ember Light').focus();
  await page.keyboard.press('ArrowRight');
  await page.keyboard.press('Enter');
  await wears(page, 'high-contrast-light');
  await page.emulateMedia({ colorScheme: 'dark' });
  await wears(page, 'ember-dark');
});

test('searching settings shows the right part of the theme page', async ({ openApp }) => {
  const page = await openApp();
  await page.keyboard.press('Meta+Comma');
  const search = page.getByRole('searchbox', { name: 'Search settings' });
  const found = page.getByRole('region', { name: 'Theme', exact: true });
  const licenses = found.getByRole('button', { name: 'Color sources and licenses' });
  await search.fill('contrast');
  await expect(card(page, 'High Contrast Dark')).toBeVisible();
  await expect(licenses).toBeHidden();
  await search.fill('license');
  await expect(licenses).toBeVisible();
  await expect(card(page, 'High Contrast Dark')).toBeHidden();
});

test('with the mouse resting on a card, a theme chosen in the palette is not overridden by it', async ({
  openApp,
}) => {
  const page = await openApp();
  await openThemes(page);
  await page.getByRole('radio', { name: 'Single theme' }).click();
  // With the palette open the grid is not in the accessibility tree, so find cards by CSS.
  const nord = page.locator('[role="radio"][data-theme="nord"]');
  await nord.hover();
  await wears(page, 'nord');
  await nord.evaluate((one) => {
    one.addEventListener('pointerout', () => one.setAttribute('data-mouse', 'away'));
    one.addEventListener('pointerover', () => one.setAttribute('data-mouse', 'back'));
  });
  await page.keyboard.press('Meta+k');
  const search = page.getByRole('combobox', {
    name: 'Search requests, environments, commands, settings',
  });
  await expect(search).toBeFocused();
  await search.fill('theme dracula');
  await expect(nord).toHaveAttribute('data-mouse', 'away');
  await page.keyboard.press('Enter');
  // When the palette closes the browser reports the mouse on the card again, although nobody touched it.
  await expect(nord).toHaveAttribute('data-mouse', 'back');
  await expect(card(page, 'Dracula')).toBeChecked();
  await wears(page, 'dracula');
});
