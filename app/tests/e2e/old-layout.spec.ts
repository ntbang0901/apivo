import { expect, test } from './app';
import { fillSample } from './sample';

/** The keys an earlier version wrote, loaded directly, then the app opened with this version. */
test('an existing user opens to exactly what they arranged, and no key is deleted', async ({
  openApp,
  workspace,
  server,
  page,
}) => {
  await fillSample(workspace, server.url);
  const app = {
    'size sidebar': 180,
    'size side-panel': 700,
    'size drawer': 200,
    'bar rail': {
      // The old version wrote the whole list, every entry it had.
      order: ['mocks', 'environments', 'collections', 'datasets', 'git', 'history', 'search'],
      hidden: ['datasets', 'git'],
    },
    'bar panels': {
      order: ['info', 'variables', 'snippets', 'sends', 'changes'],
      hidden: ['snippets'],
    },
    'bar status': { order: [], hidden: ['cookies', 'console'] },
    'sides swapped': false,
  };
  const own = {
    sidebar: 'environments',
    'last sidebar': 'collections',
    sidePanel: 'variables',
    drawer: 'terminal',
    'tree filters': true,
  };
  for (const [key, value] of Object.entries(app)) {
    await workspace.call('state.set', { key, value, app: true });
  }
  for (const [key, value] of Object.entries(own)) {
    await workspace.call('state.set', { key, value });
  }
  await openApp();
  await expect(page.getByRole('treeitem', { name: /API cửa hàng/ })).toBeVisible();
  // Nothing pressed, no new key written yet.
  expect((await workspace.call('state.all')).workspace).not.toHaveProperty(['open sections']);
  await page.getByRole('treeitem', { name: /API cửa hàng/ }).click();
  await page.getByRole('treeitem', { name: /Đăng nhập/ }).click();

  // With Environments selected the Items tab is lit and that section opens with Collections.
  const rail = page.getByRole('navigation', { name: 'Main sections' });
  await expect(rail.getByRole('button', { name: 'Items', exact: true })).toHaveAttribute(
    'aria-pressed',
    'true',
  );
  const sidebar = page.getByTestId('sidebar');
  const head = (name: string) => sidebar.getByRole('button', { name, exact: true });
  await expect(head('Collections')).toHaveAttribute('aria-expanded', 'true');
  await expect(head('Environments')).toHaveAttribute('aria-expanded', 'true');

  // Order and hidden entries apply within each group.
  const sections = await sidebar
    .locator('[data-section]')
    .evaluateAll((all) => all.map((one) => one.getAttribute('data-section')));
  expect(sections).toEqual(['mocks', 'environments', 'collections', 'runs', 'trash']);
  await expect(rail.getByRole('button', { name: 'Git' })).toHaveCount(0);
  await expect(rail.getByRole('button', { name: 'History' })).toBeVisible();

  const width = (id: string) =>
    page.locator(`#${id}`).evaluate((element) => (element as HTMLElement).offsetWidth);
  // An old size outside the new limits is pulled inside.
  await expect.poll(() => width('sidebar')).toBe(200);
  await expect.poll(() => width('side-panel')).toBe(520);
  await expect(page.locator('#drawer')).toBeVisible();

  await expect(page.locator('aside')).toHaveAttribute('aria-label', 'Variables');
  const icons = page.locator('aside [data-bar-item]');
  await expect
    .poll(() => icons.evaluateAll((all) => all.map((one) => one.getAttribute('data-bar-item'))))
    // A section added since then shows up too.
    .toEqual(['chat', 'info', 'variables', 'sends', 'changes']);

  // Hiding Cookies in the old version does not lose the Tools menu.
  const status = page.getByRole('contentinfo');
  await expect(status.getByRole('button', { name: 'Tools' })).toBeVisible();
  await expect(status.getByRole('button', { name: /Console/ })).toHaveCount(0);

  // No key is deleted.
  const kept = await workspace.call('state.all');
  for (const [key, value] of Object.entries(app)) expect(kept.app[key], key).toEqual(value);
  for (const key of Object.keys(own)) expect(kept.workspace, key).toHaveProperty([key]);

  await openApp();
  await expect.poll(() => width('sidebar')).toBe(200);
  await expect(head('Environments')).toHaveAttribute('aria-expanded', 'true');
});
