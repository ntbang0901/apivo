import { expect, test } from './app';

test('the plus button creates a request in its own pane; right click shows other kinds', async ({
  openApp,
}) => {
  const page = await openApp();
  await page.keyboard.press('Meta+t');
  await page.keyboard.type('https://a.test/mot');
  await page.keyboard.press('Meta+t');
  await page.keyboard.type('https://a.test/hai');
  await page.getByRole('tab', { selected: true }).first().click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Split right' }).click();
  const panes = page.locator('[data-tabset]');
  await expect(panes).toHaveCount(2);
  const left = panes.first();
  const plus = left.getByRole('button', { name: 'Create a new request' });
  await plus.click();
  await expect(left.locator('[data-tab]')).toHaveCount(2);
  await expect(panes.last().locator('[data-tab]')).toHaveCount(1);
  await expect(page.getByRole('menu')).toHaveCount(0);
  const address = left.getByRole('combobox', { name: 'URL' }).filter({ visible: true });
  await expect(address).toBeFocused();
  await plus.click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'WebSocket' }).click();
  await expect(left.locator('[data-tab]')).toHaveCount(3);
});
