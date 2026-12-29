import { expect, test } from './app';

test('⌘N opens the new menu, typing searches, Enter creates', async ({ openApp }) => {
  const page = await openApp();
  const menu = page.getByRole('menu').first();
  await page.keyboard.press('Meta+n');
  const box = menu.getByRole('textbox');
  await expect(box).toBeFocused();
  await expect(menu.getByRole('menuitem').first()).toHaveText(/Request/);
  await expect(menu.getByRole('menuitem', { name: 'gRPC' })).toHaveCount(0);

  await page.keyboard.type('gr');
  await expect(menu.getByRole('menuitem', { name: /gRPC/ })).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(page.getByRole('menu')).toHaveCount(0);

  await page.keyboard.press('Meta+n');
  await expect(box).toHaveValue('');
  await page.keyboard.type('websocket');
  await page.keyboard.press('Enter');
  await expect(page.getByRole('menu')).toHaveCount(0);
  await expect(page.locator('[data-tab]')).toHaveCount(1);
  await expect(page.locator('[data-tab]')).toHaveText(/WS|WebSocket/i);

  await page.keyboard.press('Meta+n');
  await page.keyboard.type('zzzz');
  await expect(menu.getByText('No matches')).toBeVisible();
  await page.keyboard.press('Enter');
  await expect(box).toBeFocused();
});

test('move in the new menu with arrows; typing goes back to the search box', async ({
  openApp,
}) => {
  const page = await openApp();
  await page.keyboard.press('Meta+n');
  const menu = page.getByRole('menu').first();
  const box = menu.getByRole('textbox');
  await expect(box).toBeFocused();
  await page.keyboard.press('ArrowDown');
  await expect(menu.getByRole('menuitem').nth(1)).toBeFocused();
  await page.keyboard.press('ArrowDown');
  await expect(menu.getByRole('menuitem').nth(2)).toBeFocused();
  await page.keyboard.type('mock');
  await expect(box).toHaveValue('mock');
  await expect(menu.getByRole('menuitem')).toHaveCount(1);
  await box.fill('');

  // Enter right on opening enters the Request submenu; Enter again gives an HTTP request.
  await page.keyboard.press('Enter');
  const http = page.getByRole('menuitem', { name: /HTTP/ });
  await expect(http).toBeFocused();
  await page.keyboard.press('Enter');
  await expect(page.getByRole('menu')).toHaveCount(0);
  await expect(page.getByRole('combobox', { name: 'URL' }).filter({ visible: true })).toBeFocused();
});

test('hovering an entry then typing still searches, and works with the sidebar hidden', async ({
  openApp,
}) => {
  const page = await openApp();
  await page.getByRole('button', { name: 'Create', exact: true }).click();
  const menu = page.getByRole('menu').first();
  const box = menu.getByRole('textbox');
  await expect(box).toBeFocused();
  await menu.getByRole('menuitem', { name: /Mock/ }).hover();
  await page.keyboard.type('coll');
  await expect(box).toHaveValue('coll');
  await page.keyboard.press('Escape');
  await expect(page.getByRole('menu')).toHaveCount(0);

  await page.keyboard.press('Meta+\\');
  await expect(page.getByRole('button', { name: 'Create', exact: true })).toBeHidden();
  await page.keyboard.press('Meta+n');
  await expect(box).toBeFocused();
  await page.mouse.click(700, 600);
  await expect(page.getByRole('menu')).toHaveCount(0);
});

test('closing the new menu with Esc returns focus to where you were typing', async ({
  openApp,
}) => {
  const page = await openApp();
  const box = page.getByRole('menu').first().getByRole('textbox');
  await page.keyboard.press('Meta+t');
  const address = page.getByRole('combobox', { name: 'URL' }).filter({ visible: true });
  await expect(address).toBeFocused();
  await page.keyboard.type('https://');
  const peek = async () => {
    await page.keyboard.press('Meta+n');
    await expect(box).toBeFocused();
    await page.keyboard.type('mock');
    await page.keyboard.press('ArrowDown');
    await page.keyboard.press('Escape');
    await expect(page.getByRole('menu')).toHaveCount(0);
    await expect(address).toBeFocused();
  };
  await peek();
  await page.keyboard.press('Meta+\\');
  await expect(page.getByRole('button', { name: 'Create', exact: true })).toBeHidden();
  await address.click();
  await peek();
  await page.keyboard.type('a.test');
  await expect(address).toHaveValue('https://a.test');

  // Choosing an entry moves focus to the new tab, not back to the old place.
  await page.keyboard.press('Meta+n');
  await page.keyboard.type('websocket');
  await page.keyboard.press('Enter');
  await expect(page.locator('[data-tab]')).toHaveCount(2);
  await expect(address).toHaveValue('');
  await expect(address).toBeFocused();
});
