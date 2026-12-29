import type { Page } from '@playwright/test';
import { blankCollection, blankRequest } from '../../src/state/blank';
import { expect, openSection, type TestWorkspace, test } from './app';
import { fillSample } from './sample';

const sidebar = (page: Page) => page.getByTestId('sidebar');
const head = (page: Page, name: string) => sidebar(page).getByRole('button', { name, exact: true });
const roots = (page: Page) => page.locator('[role="treeitem"][aria-level="1"]');

async function collections({ add }: TestWorkspace) {
  for (const name of ['Orders', 'Kho', 'Vận chuyển']) {
    await add({ kind: 'collection', ...blankCollection(name) });
  }
}

test('pin a collection with the star: first even after reopening, unpinned back to its place', async ({
  openApp,
  workspace,
}) => {
  await collections(workspace);
  let page = await openApp();
  const names = () => roots(page).locator('[class*=name]').allInnerTexts();
  await roots(page).filter({ hasText: 'Vận chuyển' }).hover();
  await page.getByRole('button', { name: 'Star Vận chuyển' }).click();
  await expect.poll(names).toEqual(['Vận chuyển', 'Orders', 'Kho']);
  // Pressing the star does not open or collapse the collection.
  await expect(roots(page).filter({ hasText: 'Vận chuyển' })).toHaveAttribute(
    'aria-expanded',
    'false',
  );

  page = await openApp();
  await expect.poll(names).toEqual(['Vận chuyển', 'Orders', 'Kho']);
  // Pinning while filtering does not lose the row.
  const filter = page.getByRole('searchbox', { name: 'Filter by name, URL, method, tag' });
  await filter.fill('kho');
  await roots(page).first().hover();
  await page.getByRole('button', { name: 'Star Kho' }).click();
  await expect(roots(page).filter({ hasText: 'Kho' })).toBeVisible();
  await filter.fill('');
  await roots(page).filter({ hasText: 'Kho' }).getByRole('button', { name: 'Starred' }).click();
  await roots(page)
    .filter({ hasText: 'Vận chuyển' })
    .getByRole('button', { name: 'Starred' })
    .click();
  await expect.poll(names).toEqual(['Orders', 'Kho', 'Vận chuyển']);
});

test('collapsible sections can be open together, remembered across launches, showing match counts while filtering', async ({
  openApp,
  workspace,
  server,
}) => {
  await fillSample(workspace, server.url);
  let page = await openApp();
  await expect(head(page, 'Environments')).toHaveAttribute('aria-expanded', 'false');
  await openSection(page, 'Environments');
  await expect(sidebar(page).getByRole('button', { name: 'Use Production' })).toBeVisible();
  await expect(page.getByRole('tree')).toBeVisible();
  const line = page.getByRole('separator', { name: 'Sidebar section height' });
  await expect(line).toHaveAttribute('aria-valuenow', '50');

  page = await openApp();
  await expect(head(page, 'Environments')).toHaveAttribute('aria-expanded', 'true');
  // Keyboard: left collapses, right expands, down enters the list.
  await head(page, 'Environments').focus();
  await page.keyboard.press('ArrowLeft');
  await expect(head(page, 'Environments')).toHaveAttribute('aria-expanded', 'false');
  await page.getByRole('searchbox', { name: 'Filter by name, URL, method, tag' }).fill('pro');
  await expect(sidebar(page).locator('[data-section="environments"] header')).toContainText('1');
  await head(page, 'Collections').focus();
  await page.keyboard.press('ArrowDown');
  await expect(page.getByRole('tree')).toBeFocused();
});

test('the Trash and Runs sections go straight to their pages', async ({ openApp }) => {
  const page = await openApp();
  await head(page, 'Trash').click();
  await expect(page.getByRole('tab', { name: 'Trash' })).toBeVisible();
  await head(page, 'Runs').click();
  await expect(page.getByRole('tab', { name: 'Runs' })).toBeVisible();
});

test("an unnamed request's tab shows the end of the address, the whole on hover or Tab", async ({
  openApp,
}) => {
  const page = await openApp();
  const address = page.getByRole('combobox', { name: 'URL' }).filter({ visible: true });
  const tabs = page.getByRole('tablist').first().getByRole('tab');
  for (const path of ['/orders/12', '/books/12']) {
    await page.keyboard.press('Meta+t');
    await address.fill(`https://a.example${path}`);
  }
  await expect(tabs.locator('[data-tail] bdi')).toHaveText(['orders/12', 'books/12']);
  // The spoken name still has the whole path.
  await expect(page.getByRole('tab', { name: /\/orders\/12/ })).toBeVisible();

  await address.fill('https://a.example/books/add');
  await expect(tabs.locator('[data-tail] bdi')).toHaveText(['orders/12', 'add']);
  await address.fill('https://a.example');
  await expect(tabs.locator('[data-tail] bdi')).toHaveText(['orders/12', 'a.example']);

  await tabs.first().hover();
  await expect(page.getByText('GET https://a.example/orders/12')).toBeVisible();
  await tabs.last().focus();
  await page.keyboard.press('ArrowLeft');
  await expect(page.getByText('GET https://a.example/orders/12')).toBeVisible();
});

test('a named request keeps its name on the tab', async ({ openApp, workspace }) => {
  const collection = await workspace.add({ kind: 'collection', ...blankCollection('Kho') });
  await workspace.add(
    { kind: 'request', ...blankRequest({ name: 'Tồn kho', url: '/stock/all' }) },
    { parent: collection },
  );
  const page = await openApp();
  await page.getByRole('treeitem', { name: /Kho/ }).click();
  await page.getByRole('treeitem', { name: /Tồn kho/ }).click();
  await expect(page.getByRole('tablist').first().getByRole('tab')).toHaveText([/Tồn kho/]);
  await expect(page.locator('[data-tab] [data-tail]')).toHaveCount(0);
});

test('the Variables panel: missing variables first, edit on the row, Esc restores the old value', async ({
  openApp,
  workspace,
  server,
}) => {
  const variable = (name: string, value: string) => ({
    name,
    value,
    description: '',
    secret: false,
    enabled: true,
  });
  const collection = await workspace.add({
    kind: 'collection',
    ...blankCollection('Giỏ'),
    variables: [variable('cartUrl', server.url), variable('coupon', ''), variable('unused', 'x')],
  });
  await workspace.add(
    { kind: 'request', ...blankRequest({ name: 'Add', url: '{{cartUrl}}/add?c={{coupon}}' }) },
    { parent: collection },
  );
  const page = await openApp();
  await page.getByRole('treeitem', { name: /Giỏ/ }).click();
  await page.getByRole('treeitem', { name: /Add/ }).click();
  await page.getByRole('button', { name: 'Request variables' }).click();
  const used = page.getByRole('region', { name: 'Used by this request' });
  await expect(used.getByRole('button')).toHaveText([/coupon/, /cartUrl/]);
  await expect(used.getByText('1 needs a value')).toBeVisible();

  await used.getByRole('button', { name: /coupon/ }).click();
  const input = page.getByRole('textbox', { name: 'Value of coupon' });
  await input.fill('bỏ');
  await input.press('Escape');
  await expect(used.getByText('1 needs a value')).toBeVisible();

  await used.getByRole('button', { name: /coupon/ }).click();
  await input.pressSequentially('GIAM10');
  await input.press('Enter');
  await expect(used.getByText('1 needs a value')).toHaveCount(0);
  await expect(used.locator('[data-lacking]')).toHaveCount(0);
  // The group below changes at once.
  await expect(
    page.getByRole('region', { name: 'Giỏ' }).getByRole('button', { name: /coupon/ }),
  ).toContainText('GIAM10');

  await page.getByRole('searchbox', { name: 'Find a variable' }).fill('unu');
  await expect(used).toHaveCount(0);
});

test('the Variables panel: a multiline value keeps every line, Enter saves and Shift+Enter breaks the line', async ({
  openApp,
  workspace,
}) => {
  const collection = await workspace.add({
    kind: 'collection',
    ...blankCollection('Kho'),
    variables: [
      { name: 'note', value: 'một\nhai\nba', description: '', secret: false, enabled: true },
    ],
  });
  await workspace.add(
    { kind: 'request', ...blankRequest({ name: 'Send', url: '/x?note={{note}}' }) },
    { parent: collection },
  );
  const page = await openApp();
  await page.getByRole('treeitem', { name: /Kho/ }).click();
  await page.getByRole('treeitem', { name: /Send/ }).click();
  await page.getByRole('button', { name: 'Request variables' }).click();
  const used = page.getByRole('region', { name: 'Used by this request' });
  const input = page.getByRole('textbox', { name: 'Value of note' });
  const edit = async (keys: string[], after: string) => {
    await used.getByRole('button', { name: /note/ }).click();
    for (const key of keys) await page.keyboard.press(key);
    await expect(input).toHaveValue(after);
    await page.keyboard.press('Enter');
    await expect(input).toHaveCount(0);
  };
  await edit(['Meta+ArrowDown', 'x'], 'một\nhai\nbax');
  await edit(['Meta+ArrowDown', 'Shift+Enter', 'y'], 'một\nhai\nbax\ny');
  await expect
    .poll(async () => {
      const variables = await workspace.call('variables.visible', { item: collection });
      return variables.find(({ name }) => name === 'note')?.value;
    })
    .toBe('một\nhai\nbax\ny');
});

test('the Variables panel: the count of variables needing values includes missing vault items', async ({
  openApp,
  workspace,
}) => {
  const collection = await workspace.add({ kind: 'collection', ...blankCollection('Kho') });
  await workspace.add(
    { kind: 'request', ...blankRequest({ name: 'Send', url: '/x?a={{vault:Chưa có}}&b={{la}}' }) },
    { parent: collection },
  );
  const page = await openApp();
  await page.getByRole('treeitem', { name: /Kho/ }).click();
  await page.getByRole('treeitem', { name: /Send/ }).click();
  await page.getByRole('button', { name: 'Request variables' }).click();
  const used = page.getByRole('region', { name: 'Used by this request' });
  await expect(used.locator('[data-lacking]')).toHaveCount(2);
  await expect(used.getByText('2 need a value')).toBeVisible();
  // With no global variables yet their place and how to add still show.
  await expect(page.getByRole('region', { name: 'Globals' })).toBeVisible();
});

test('the narrowest Variables panel in English: the panel title keeps all its text', async ({
  openApp,
  workspace,
  page,
}) => {
  const settings = await workspace.call('settings.get', {});
  await workspace.call('settings.set', { settings: { ...settings, language: 'en' } });
  await page.setViewportSize({ width: 880, height: 640 });
  await openApp();
  await page.keyboard.press('Meta+t');
  await page.getByRole('button', { name: 'Request variables' }).click();
  await expect(page.locator('#side-panel')).toHaveCSS('width', '240px');
  const title = page.locator('aside').getByRole('heading', { name: 'Request variables' });
  const [needs, has] = await title.evaluate((h2) => [h2.scrollWidth, h2.clientWidth]);
  expect(needs).toBeLessThanOrEqual(has ?? 0);
});
