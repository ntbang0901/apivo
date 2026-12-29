import { join } from 'node:path';
import type { Page } from '@playwright/test';
import { blankCollection, blankRequest } from '../../src/state/blank';
import { expect, test } from './app';

const events = (page: Page) => page.getByRole('listbox', { name: 'Events' });
const address = (page: Page) => page.getByRole('combobox', { name: 'URL' });

async function sendNew(page: Page, url: string) {
  await page.keyboard.press('Meta+t');
  await expect(address(page)).toBeFocused();
  await page.keyboard.insertText(url);
  await page.keyboard.press('Meta+Enter');
}

test('events show as they arrive, filter and open them, and on stopping the script still runs on what arrived', async ({
  openApp,
  server,
  workspace,
}) => {
  const afterResponse =
    "pm.test('đã nhận tin đầu', () => pm.expect(pm.response.text()).to.include('tin số 1'));";
  const shop = await workspace.add({ kind: 'collection', ...blankCollection('Cửa hàng') });
  const request = blankRequest({
    name: 'Giá sách',
    url: `${server.url}/su-kien`,
    scripts: { beforeRequest: '', afterResponse },
  });
  await workspace.add({ kind: 'request', ...request }, { parent: shop });
  const page = await openApp();
  await page.getByRole('treeitem', { name: /Cửa hàng/ }).click();
  await page.getByRole('treeitem', { name: /Giá sách/ }).dblclick();
  await page.keyboard.press('Meta+Enter');

  await expect(page.getByText('Receiving', { exact: true })).toBeVisible();
  await expect(events(page).getByRole('option').first()).toContainText('tin số 1');

  await page.getByRole('combobox', { name: 'Event type' }).click();
  await page.getByRole('option', { name: /^giá/ }).click();
  await events(page).getByRole('option').first().click();
  const detail = page.getByRole('region', { name: 'Event details' });
  await expect(detail).toContainText('45003');
  const rows = await events(page).getByRole('option').count();
  await expect.poll(() => events(page).getByRole('option').count()).toBeGreaterThan(rows);

  await page.getByRole('button', { name: /^Stop receiving/ }).click();
  await expect(page.getByText(/^You stopped at/)).toBeVisible();
  // What was filtered and viewed is still there once received.
  await expect(detail).toContainText('45003');
  await page.getByRole('tab', { name: 'Test results 1/1' }).click();
  await expect(page.getByText('đã nhận tin đầu')).toBeVisible();

  const sends = await workspace.call('history.list', {});
  const opened = await workspace.call('history.open', { id: sends[0]?.id ?? 0 });
  expect(opened.report.response?.cut?.by).toBe('stopped');
  expect(opened.bodySaved).toBe(true);
});

test('a line log shows gradually, and closing the tab while receiving closes the connection', async ({
  openApp,
  server,
}) => {
  const page = await openApp();
  await sendNew(page, `${server.url}/nhat-ky`);
  const log = page.getByRole('textbox', { name: 'Body being received' });
  await expect(log).toContainText('"dong":1,');
  await expect(log).toContainText('"dong":4,');

  await page.keyboard.press('Meta+w');
  // Closing an unsaved tab asks first; choose discard.
  const discard = page.getByRole('button', { name: "Don't save" });
  if (await discard.isVisible()) await discard.click();
  await expect(log).toHaveCount(0);
  await sendNew(page, `${server.url}/echo`);
  await expect(page.getByText('200 OK')).toBeVisible();
});

test('once received you stay on the same section, view and reading place', async ({
  openApp,
  server,
}) => {
  const page = await openApp();
  const stop = page.getByRole('button', { name: /^Stop receiving/ });
  const stopped = page.getByText(/^You stopped at/);
  await sendNew(page, `${server.url}/su-kien`);
  await expect(events(page)).toContainText('tin số 19', { timeout: 15_000 });
  await stop.click();
  await expect(stopped).toBeVisible();
  await expect(events(page)).toContainText('tin số 19');
  await expect(events(page).getByRole('option').last()).toBeInViewport();

  await page.getByRole('button', { name: 'Server-Sent Events' }).click();
  await page.getByRole('menuitem', { name: 'Raw', exact: true }).click();
  await page.keyboard.press('Meta+Enter');
  const text = page.getByRole('textbox', { name: 'Body being received' });
  // Not received long enough to read anything, the response pane opens from the start.
  await expect(text).toContainText('tin số 19', { timeout: 15_000 });
  await expect(text).toHaveCSS('font-family', /mono/i);
  await stop.click();
  await expect(stopped).toBeVisible();
  await expect(page.getByRole('textbox', { name: 'Response body' })).toContainText('tin số 19');
  const fromEnd = () =>
    page.getByRole('textbox', { name: 'Response body' }).evaluate((body) => {
      const { scrollHeight, scrollTop, clientHeight } = body.closest('.cm-scroller') as Element;
      return scrollHeight - scrollTop - clientHeight;
    });
  await expect.poll(fromEnd).toBeLessThan(30);

  await page.keyboard.press('Meta+Enter');
  await expect(text).toBeVisible();
  const headers = page.getByRole('tablist', { name: 'Response sections' }).getByRole('tab', {
    name: /^Headers/,
  });
  await headers.click();
  await stop.click();
  await expect(stopped).toBeVisible();
  await expect(headers).toHaveAttribute('aria-selected', 'true');
});

test('a pane folded while receiving still follows the newest event', async ({
  openApp,
  server,
}) => {
  const page = await openApp();
  await page.setViewportSize({ width: 1440, height: 900 });
  await sendNew(page, `${server.url}/su-kien`);
  await page.getByRole('contentinfo').getByRole('button', { name: 'Right panel' }).click();
  await expect(events(page)).toContainText('tin số 10');
  await page.setViewportSize({ width: 880, height: 640 });
  await expect(events(page)).toContainText('tin số 19');
  const fromEnd = () =>
    events(page).evaluate((list) => list.scrollHeight - list.scrollTop - list.clientHeight);
  await expect.poll(fromEnd).toBeLessThan(30);
});

test('reloading or closing the tab before headers leaves no connection running', async ({
  openApp,
  server,
}) => {
  const page = await openApp();
  await sendNew(page, `${server.url}/su-kien`);
  await expect(events(page).getByRole('option').first()).toBeVisible();
  expect([...server.open]).toEqual(['/su-kien']);
  await openApp();
  await expect.poll(() => [...server.open]).toEqual([]);

  await sendNew(page, `${server.url}/su-kien-tre`);
  await expect.poll(() => [...server.open]).toEqual(['/su-kien-tre']);
  await page.keyboard.press('Meta+w');
  await expect(page.getByRole('tab', { name: /su-kien-tre/ })).toHaveCount(0);
  await expect.poll(() => [...server.open], { timeout: 10_000 }).toEqual([]);
});

test('a response starting to arrive while in another workspace is still seen on return and can be stopped', async ({
  openApp,
  server,
  bridge,
}) => {
  const other = { path: join(bridge.folder, 'rieng'), name: 'Việc riêng' };
  await bridge.call('workspace.create', other);
  const page = await openApp();
  const switcher = page.getByRole('button', { name: /^Switch workspace, / });
  const here =
    (await switcher.getAttribute('aria-label'))?.replace(/^Switch workspace, | is open$/g, '') ??
    '';
  const goTo = async (name: string) => {
    await switcher.click();
    await page.getByRole('combobox', { name: 'Find a workspace' }).fill(name);
    await page.keyboard.press('Enter');
    await expect(switcher).toHaveAccessibleName(`Switch workspace, ${name} is open`);
  };
  await sendNew(page, `${server.url}/mot-tin-tre`);
  await expect.poll(() => [...server.open]).toEqual(['/mot-tin-tre']);
  await goTo(other.name);
  // The server sends one message then goes silent, so coming back nothing arrives to redraw.
  await page.waitForTimeout(2500);
  await goTo(here);
  await expect(events(page).getByRole('option')).toHaveCount(1);
  await page.getByRole('button', { name: /^Stop receiving/ }).click();
  await expect(page.getByText(/^You stopped at/)).toBeVisible();
  await expect(events(page).getByRole('option')).toHaveCount(1);
});
