import type { Page } from '@playwright/test';
import { blankCollection, blankRequest, type DocOf } from '../../src/state/blank';
import { exampleOf } from '../examples';
import { expect, openTool, test } from './app';
import { fillSample } from './sample';

/** The first response row: narrow panes gather sections into one button, wide ones show a tab row. */
const head = (page: Page) => page.locator('[data-response-row="head"]').filter({ visible: true });
const folded = (page: Page, name = '') =>
  head(page).getByRole('button', { name: new RegExp(`^Response section: ${name}`) });

async function openSection(page: Page, name: string) {
  const tab = head(page).getByRole('tab', { name: new RegExp(`^${name}`) });
  // Right after sending there is no section row yet; wait for it to take shape.
  await expect(tab.or(folded(page)).first()).toBeVisible();
  if (await tab.isVisible()) return tab.click();
  await folded(page).click();
  await page.getByRole('menuitem', { name: new RegExp(`^${name}`) }).click();
}

test('double clicking the opening button keeps the dialog; clicking the backdrop closes it', async ({
  openApp,
}) => {
  const page = await openApp();
  await page.keyboard.press('Meta+Comma');
  await page.getByTestId('editor').getByRole('button', { name: 'Data', exact: true }).click();
  await page.getByRole('button', { name: 'Export settings…' }).dblclick();
  const dialog = page.getByRole('dialog');
  await expect(dialog).toBeVisible();
  await page.waitForTimeout(300);
  await expect(dialog).toBeVisible();
  await page.mouse.click(10, 300);
  await expect(dialog).toHaveCount(0);
});

test.describe('an 880 px window at 150%', () => {
  test.use({ viewport: { width: 880, height: 700 } });

  test('every response section is reachable by mouse and keyboard', async ({
    openApp,
    workspace,
    server,
  }) => {
    const { list } = await fillSample(workspace, server.url);
    const { doc, revision } = await workspace.call('item.read', { id: list });
    const examples = [exampleOf('Mốc cũ', { baseline: true })];
    const saved = { ...(doc as DocOf<'request'>), examples };
    await workspace.call('item.save', { id: list, doc: saved, revision });
    const settings = await workspace.call('settings.get', {});
    await workspace.call('settings.set', { settings: { ...settings, zoom: 150 } });
    const page = await openApp();
    await page.getByRole('button', { name: 'Sidebar', exact: true }).click();
    await page.getByRole('treeitem', { name: /API cửa hàng/ }).click();
    await page.getByRole('treeitem', { name: /Sách/ }).click();
    await page.getByRole('treeitem', { name: /Danh sách sách/ }).dblclick();
    await page.keyboard.press('Escape');
    await page.keyboard.press('Meta+Enter');
    await expect(head(page).getByRole('button', { name: /^200/ })).toBeVisible();

    for (const name of ['Cookies', 'Test results', 'Network']) {
      await openSection(page, name);
      await expect(folded(page, name)).toBeInViewport({ ratio: 1 });
    }

    await folded(page).focus();
    await page.keyboard.press('Enter');
    await page.keyboard.press('Home');
    await page.keyboard.press('Enter');
    await expect(folded(page, 'Body')).toBeFocused();
  });
});

test.describe('the smallest window at 150%', () => {
  test.use({ viewport: { width: 880, height: 600 } });

  test('a very short response pane can still scroll to the body', async ({
    openApp,
    workspace,
    server,
  }) => {
    await fillSample(workspace, server.url);
    const settings = await workspace.call('settings.get', {});
    await workspace.call('settings.set', { settings: { ...settings, zoom: 150 } });
    const page = await openApp();
    await page.getByRole('button', { name: 'Sidebar', exact: true }).click();
    await page.getByRole('treeitem', { name: /API cửa hàng/ }).click();
    await page.getByRole('treeitem', { name: /Sách/ }).click();
    await page.getByRole('treeitem', { name: /Danh sách sách/ }).dblclick();
    await page.keyboard.press('Meta+Enter');
    const place = await head(page).boundingBox();
    await page.mouse.move((place?.x ?? 0) + 60, (place?.y ?? 0) + 20);
    const line = page.getByText('"items": [').filter({ visible: true });
    await expect(async () => {
      await page.mouse.wheel(0, 40);
      await expect(line).toBeInViewport({ ratio: 1, timeout: 200 });
    }).toPass({ timeout: 5000 });
  });
});

test.describe('a window at 150%', () => {
  test.use({ viewport: { width: 1440, height: 900 } });

  test('in a short response pane, switching section and scrolling the body keeps the section row still', async ({
    openApp,
    workspace,
    server,
  }) => {
    await fillSample(workspace, server.url);
    const settings = await workspace.call('settings.get', {});
    await workspace.call('settings.set', { settings: { ...settings, zoom: 150 } });
    const page = await openApp();
    await page.getByRole('treeitem', { name: /API cửa hàng/ }).click();
    await page.getByRole('treeitem', { name: /Sách/ }).click();
    await page.getByRole('treeitem', { name: /Danh sách sách/ }).dblclick();
    await page.keyboard.press('Meta+Enter');
    await openSection(page, 'Headers');
    const place = () => head(page).boundingBox();
    const before = await place();
    await openSection(page, 'Body');
    await expect(
      page.getByRole('button', { name: 'JSON' }).filter({ visible: true }),
    ).toBeVisible();
    expect(await place()).toEqual(before);
    // Before the body shows text there is nothing to scroll; the wheel would push the whole pane.
    const lines = page.getByRole('region', { name: 'Response body' }).locator('.cm-line');
    await expect(lines.first()).toHaveText(/\S/);
    await page.mouse.move((before?.x ?? 0) + 60, (before?.y ?? 0) + 70);
    await page.mouse.wheel(0, 400);
    await page.waitForTimeout(200);
    expect(await place()).toEqual(before);
  });
});

test.describe('notices in a narrow window', () => {
  test.use({ viewport: { width: 880, height: 700 } });

  test("a showing message does not cover a dialog's primary button", async ({
    openApp,
    workspace,
  }) => {
    const settings = await workspace.call('settings.get', {});
    await workspace.call('settings.set', { settings: { ...settings, zoom: 150 } });
    const page = await openApp();
    await openTool(page, 'Cookie jar');
    const dialog = page.getByRole('dialog', { name: 'Add cookie' });
    const add = async (name: string) => {
      await page.getByRole('button', { name: 'Add cookie' }).click();
      await dialog.getByLabel('Name', { exact: true }).fill(name);
      await dialog.getByLabel('Value', { exact: true }).fill('1');
      await dialog.getByLabel('Domain', { exact: true }).fill('api.example.com');
    };
    await add('a');
    await dialog.getByRole('button', { name: 'Add', exact: true }).click();
    await expect(page.getByText('Added cookie “a”')).toBeVisible();
    await add('b');
    await expect(page.getByText('Added cookie “a”')).toBeVisible();
    await dialog.getByRole('button', { name: 'Add', exact: true }).click({ timeout: 1000 });
    await expect(page.getByText('Added cookie “b”')).toBeVisible();
  });
});

test.describe('a long notice in a short window', () => {
  test.use({ viewport: { width: 880, height: 600 } });

  test("a multiline message does not cover the dialog's corner close button", async ({
    openApp,
    workspace,
  }) => {
    const settings = await workspace.call('settings.get', {});
    await workspace.call('settings.set', { settings: { ...settings, zoom: 150 } });
    const page = await openApp();
    await openTool(page, 'Cookie jar');
    const dialog = page.getByRole('dialog', { name: 'Add cookie', exact: true });
    await page.getByRole('button', { name: 'Add cookie' }).click();
    await dialog.getByLabel('Name', { exact: true }).fill('ten-cookie-rat-dai-'.repeat(8));
    await dialog.getByLabel('Value', { exact: true }).fill('1');
    await dialog.getByLabel('Domain', { exact: true }).fill('api.example.com');
    await dialog.getByRole('button', { name: 'Add', exact: true }).click();
    await page.getByRole('button', { name: 'Add cookie' }).click();
    await expect(page.getByText(/^Added cookie/)).toBeVisible();
    await dialog.getByRole('button', { name: 'Close', exact: true }).click({ timeout: 1000 });
    await expect(dialog).toHaveCount(0);
  });
});

test('a password typed directly in the authorization pane is masked until the eye is pressed', async ({
  openApp,
  workspace,
}) => {
  const shop = await workspace.add({ kind: 'collection', ...blankCollection('API') });
  const request = blankRequest();
  await workspace.add(
    { kind: 'request', ...request, name: 'Đăng nhập', auth: { type: 'basic' } },
    { parent: shop },
  );
  const page = await openApp();
  await page.getByRole('treeitem', { name: /API/ }).click();
  await page.getByRole('treeitem', { name: /Đăng nhập/ }).dblclick();
  await page.getByRole('tab', { name: 'Authorization' }).click();
  const field = page.getByRole('combobox', { name: 'Password', exact: true });
  await field.fill('mo-khoa-{{ma}}');
  const masked = () =>
    field.evaluate((input) =>
      [...(input.parentElement?.querySelectorAll('[aria-hidden] span') ?? [])]
        .filter(
          (part) => getComputedStyle(part).getPropertyValue('-webkit-text-security') === 'disc',
        )
        .map((part) => part.textContent)
        .join(''),
    );
  expect(await masked()).toBe('mo-khoa-');
  await page.getByRole('button', { name: 'Show value' }).click();
  expect(await masked()).toBe('');
});

test('a private key typed into a multiline box is also masked until revealed', async ({
  openApp,
  workspace,
}) => {
  const shop = await workspace.add({ kind: 'collection', ...blankCollection('API') });
  const auth = { type: 'jwt', algorithm: 'RS256', privateKey: 'dong-mot\n{{duoi}} dong-hai' };
  await workspace.add({ kind: 'request', ...blankRequest(), name: 'Ký', auth }, { parent: shop });
  const page = await openApp();
  await page.getByRole('treeitem', { name: /API/ }).click();
  await page.getByRole('treeitem', { name: /Ký/ }).dblclick();
  await page.getByRole('tab', { name: 'Authorization' }).click();
  const field = page.getByRole('textbox', { name: 'Private key' });
  /** The text readable on screen. */
  const readable = () =>
    field.evaluate((content) => {
      const words = document.createTreeWalker(content, NodeFilter.SHOW_TEXT);
      let seen = '';
      for (let node = words.nextNode(); node; node = words.nextNode()) {
        const parent = node.parentElement as HTMLElement;
        const hidden = getComputedStyle(parent).getPropertyValue('-webkit-text-security');
        if (hidden !== 'disc') seen += node.textContent;
      }
      return seen;
    });
  await expect.poll(readable).toBe('{{duoi}}');
  await field.press('Meta+ArrowDown');
  await page.keyboard.type(' them');
  await expect.poll(readable).toBe('{{duoi}}');
  await page.getByRole('button', { name: 'Show value' }).click();
  await expect.poll(readable).toBe('dong-mot{{duoi}} dong-hai them');
});

test('the settings page does not scroll sideways despite long paths and a narrow pane', async ({
  openApp,
}) => {
  const page = await openApp();
  await page.setViewportSize({ width: 960, height: 640 });
  await page.keyboard.press('Meta+Comma');
  for (const name of ['Shortcuts', 'Data']) {
    await page.getByTestId('editor').getByRole('button', { name, exact: true }).click();
    await expect(
      page.getByTestId('editor').getByRole('heading', { name, exact: true }),
    ).toBeVisible();
    const scrolled = await page.evaluate(
      () =>
        Array.from(document.querySelectorAll('*')).filter((element) => {
          const { overflowX } = getComputedStyle(element);
          return /auto|scroll/.test(overflowX) && element.scrollWidth - element.clientWidth > 1;
        }).length,
    );
    expect(scrolled).toBe(0);
  }
});

test('a long .env file: open all notes above then scroll; the variable table is not blank', async ({
  openApp,
}) => {
  const page = await openApp();
  await page.getByRole('button', { name: 'Import from a file' }).first().click();
  const dialog = page.getByRole('dialog');
  const lines = [
    ...Array.from({ length: 80 }, (_, at) => `GOC_${at}=\${HOST}/${at}`),
    ...Array.from({ length: 2000 }, (_, at) => `BIEN_${at}=${at}`),
  ];
  await dialog.getByRole('textbox').first().fill(lines.join('\n'));
  await dialog.getByRole('textbox').first().press('Meta+Enter');
  await dialog.getByRole('button', { name: /^Show (\d+ )?more/ }).click();
  const table = dialog.getByRole('table', { name: 'Variables in the file' });
  await table.hover();
  // The variable name in the middle of the scroll box after dragging to half the list.
  const middle = () =>
    table.evaluate(async (element) => {
      const scroll = element.closest('[data-scroll]') as HTMLElement;
      scroll.scrollTop = scroll.scrollHeight / 2;
      await new Promise((done) => setTimeout(done, 100));
      const box = scroll.getBoundingClientRect();
      const inputs = [...element.querySelectorAll('input')];
      return inputs.filter((input) => {
        const { top, bottom } = input.getBoundingClientRect();
        return top < box.top + box.height / 2 + 30 && bottom > box.top + box.height / 2 - 30;
      }).length;
    });
  await expect.poll(middle).toBeGreaterThan(0);
});

test('edit an unsaved request then duplicate: the copy sends exactly what was edited', async ({
  openApp,
  workspace,
  server,
}) => {
  const collection = await workspace.add({ kind: 'collection', ...blankCollection('Kho') });
  await workspace.add(
    { kind: 'request', ...blankRequest({ name: 'Xem', url: `${server.url}/books` }) },
    { parent: collection },
  );
  const page = await openApp();
  await page.getByRole('treeitem', { name: /Kho/ }).click();
  const original = page.getByRole('treeitem', { name: /Xem/ });
  await original.dblclick();
  const address = page.getByRole('combobox', { name: 'URL' }).filter({ visible: true });
  await address.press('Meta+ArrowRight');
  await page.keyboard.type('?vua=sua');
  await original.click({ button: 'right' });
  await page.getByRole('menuitem', { name: /^Duplicate/ }).click();
  await page.getByRole('treeitem', { name: /Xem \(copy\)/ }).dblclick();
  await expect(address).toHaveText(/books\?vua=sua$/);
  await page.keyboard.press('Meta+Enter');
  await expect(page.getByText('200 OK', { exact: true }).filter({ visible: true })).toBeVisible();
  await page.getByRole('button', { name: 'History', exact: true }).click();
  await expect(page.getByRole('option', { name: /books\?vua=sua/ })).toBeVisible();
});
