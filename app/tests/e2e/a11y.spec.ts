import type { Page } from '@playwright/test';
import { blankCollection } from '../../src/state/blank';
import { socket } from '../kinds';
import { a11yProblems, focusStop } from './a11yRules';
import { expect, test } from './app';
import { fillSample } from './sample';
import { startSocketServer } from './socketServer';

/** Goes through the common screens, stopping at each to inspect. */
async function walk(page: Page, check: (screen: string) => Promise<void>) {
  await check('mới mở');
  await page.getByRole('treeitem', { name: /API cửa hàng/ }).click();
  await check('collection');
  await page.getByRole('treeitem', { name: 'Sách' }).first().click();
  await page.getByRole('treeitem', { name: /Danh sách sách/ }).dblclick();
  const sections = page.getByRole('tablist', { name: 'Request sections' });
  for (const tab of await sections.getByRole('tab').all()) {
    await tab.click();
    await check(`request, ${await tab.textContent()}`);
  }
  await page.keyboard.press('Meta+Enter');
  const results = page.getByRole('tablist', { name: 'Response sections' });
  await expect(results).toBeVisible();
  for (const tab of await results.getByRole('tab').all()) {
    await tab.click();
    await check(`response, ${await tab.textContent()}`);
  }
  await page.keyboard.press('Meta+i');
  await check('khung thông tin');
  await page.keyboard.press('Meta+Alt+c');
  await check('console');
  await page.keyboard.press('Meta+Shift+e');
  await expect(page.getByText('Example saved')).toBeVisible();
  await check('vừa lưu examples');
  await page.getByRole('button', { name: 'Set as baseline' }).click();
  await page.keyboard.press('Meta+Enter');
  await page
    .getByRole('button', {
      name: /^(Matches|[0-9]+ differences? from|Partly compared with) baseline|Matches baseline/,
    })
    .click();
  await expect(page.getByRole('region', { name: 'Compare versions' })).toBeVisible();
  await check('so hai response, hai cột');
  await page.getByRole('radio', { name: 'One column' }).click();
  await check('so hai response, một cột');
  await page.getByRole('button', { name: 'Comparison rules' }).click();
  await check('cách so');
  await page.keyboard.press('Escape');
  await page.getByRole('treeitem', { name: /200 OK/ }).dblclick();
  await expect(page.getByRole('button', { name: 'Try it' })).toBeVisible();
  await check('ví dụ');
  await page.keyboard.press('Meta+k');
  await check('bảng lệnh');
  await page.keyboard.press('Escape');
  await page.keyboard.press('Meta+Shift+a');
  await check('danh sách tab');
  await page.keyboard.press('Escape');
  await page.getByRole('button', { name: 'Layout' }).click();
  await check('menu bố cục');
  await page.keyboard.press('Escape');
  await page.keyboard.press('Meta+t');
  await page.keyboard.press('Meta+s');
  await check('hộp lưu');
  await page.keyboard.press('Escape');
  await page.getByRole('button', { name: 'Environments', exact: true }).click();
  await page
    .getByRole('button', { name: /^Máy tôi/ })
    .first()
    .click();
  await check('the environment');
  await page.keyboard.press('Meta+Comma');
  const pages = page.getByRole('navigation', { name: 'Settings pages' });
  for (const link of await pages.getByRole('button').all()) {
    await link.click();
    await check(`cài đặt, ${await link.textContent()}`);
  }
}

for (const theme of ['light', 'dark'] as const) {
  test(`the main screens have names, enough contrast and no duplicate ids, ${theme}`, async ({
    openApp,
    workspace,
    server,
  }) => {
    test.setTimeout(90_000);
    await fillSample(workspace, server.url);
    const settings = await workspace.call('settings.get', {});
    await workspace.call('settings.set', { settings: { ...settings, theme } });
    const page = await openApp();
    const found: Record<string, string[]> = {};
    await walk(page, async (screen) => {
      // Waits for menus and dialogs to be fully shown; fading text cannot be measured.
      await page.waitForTimeout(250);
      const problems = await a11yProblems(page);
      if (problems.length) found[screen] = problems;
    });
    expect(found).toEqual({});
  });
}

for (const theme of ['light', 'dark'] as const) {
  test(`the WebSocket screen has names and enough contrast, ${theme}`, async ({
    openApp,
    workspace,
  }) => {
    const server = await startSocketServer();
    const message = { type: 'json' as const, text: '{ "giá": 1 }' };
    await workspace.add(
      socket({
        name: 'Vọng lại',
        url: `${server.url}/echo`,
        message,
        messages: [{ id: 'm1', name: 'Xin giá', ...message }],
      }),
      { parent: await workspace.add({ kind: 'collection', ...blankCollection('Kết nối') }) },
    );
    const settings = await workspace.call('settings.get', {});
    await workspace.call('settings.set', { settings: { ...settings, theme } });
    const page = await openApp();
    const found: Record<string, string[]> = {};
    const check = async (screen: string) => {
      await page.waitForTimeout(250);
      const problems = await a11yProblems(page);
      if (problems.length) found[screen] = problems;
    };
    await page.getByRole('treeitem', { name: /Kết nối/ }).click();
    await page.getByRole('treeitem', { name: /Vọng lại/ }).dblclick();
    await check('chưa nối');
    await page.getByRole('button', { name: 'Connect and send' }).click();
    await expect(page.getByRole('listbox', { name: 'Messages' }).getByRole('option')).toHaveCount(
      3,
    );
    await page.getByRole('listbox', { name: 'Messages' }).getByRole('option').first().click();
    await check('đã nối, đang xem một tin');
    await page.getByRole('tab', { name: 'Handshake' }).click();
    await check('bắt tay');
    await page.getByRole('tab', { name: 'Settings' }).click();
    await check('cài đặt kết nối');
    await page.getByRole('button', { name: 'More connection actions' }).click();
    await page.getByRole('menuitem', { name: 'Disconnect with a code…' }).click();
    await check('hộp ngắt với mã');
    await server.stop();
    expect(found).toEqual({});
  });
}

test('Tab goes through the whole request editor, every stop shows the focus ring, and nowhere traps', async ({
  openApp,
  workspace,
  server,
}) => {
  await fillSample(workspace, server.url);
  const page = await openApp();
  await page.getByRole('treeitem', { name: /API cửa hàng/ }).click();
  await page.getByRole('treeitem', { name: /Đăng nhập/ }).click();
  // Starts from the top of the page, not from the row just clicked in the tree.
  await page.evaluate(() => {
    document.body.tabIndex = -1;
    document.body.focus();
  });
  const seen: string[] = [];
  const hidden: string[] = [];
  for (let step = 0; step < 90; step++) {
    await page.keyboard.press('Tab');
    const stop = await focusStop(page);
    if (!stop) break;
    if (!stop.isVisible) hidden.push(stop.who);
    seen.push(stop.who);
  }
  expect(hidden).toEqual([]);
  expect(seen.length).toBeGreaterThan(20);
  expect(seen.length).toBeLessThan(90);
  expect(seen.join()).toContain('Send');
});

test('the editor uses Tab to indent; Esc then Tab leaves it', async ({ openApp }) => {
  const page = await openApp();
  await page.keyboard.press('Meta+t');
  await page.getByRole('tab', { name: 'Scripts' }).click();
  const editor = page.locator('.cm-content').first();
  await editor.click();
  await page.keyboard.press('Tab');
  await expect(editor).toBeFocused();
  await page.keyboard.press('Escape');
  await page.keyboard.press('Tab');
  await expect(editor).not.toBeFocused();
});
