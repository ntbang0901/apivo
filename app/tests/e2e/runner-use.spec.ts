import { readFile } from 'node:fs/promises';
import { join } from 'node:path';
import type { Locator, Page } from '@playwright/test';
import { blankConfig } from '../../src/features/runner/config';
import { blankCollection, blankEnvironment, blankRequest } from '../../src/state/blank';
import { expect, type TestWorkspace, test } from './app';

/** Ways of using collection runs that going straight through does not meet. */

const button = (page: Page, name: string | RegExp) =>
  page.getByRole('button', { name, exact: typeof name === 'string' }).filter({ visible: true });
const again = (page: Page) => button(page, 'Rerun');
const results = (page: Page) => page.getByRole('listbox', { name: 'Results by request' });
const summary = (page: Page) => page.getByRole('region', { name: 'Summary' });

const shop = ({ add }: TestWorkspace) => add({ kind: 'collection', ...blankCollection('Kho') });
const put = ({ add }: TestWorkspace, parent: string, name: string, url: string, test = '') =>
  add(
    {
      kind: 'request',
      ...blankRequest({ name, url, scripts: { beforeRequest: '', afterResponse: test } }),
    },
    { parent },
  );

/** Selects the collection in the tree then opens the run setup by key. */
async function openSetup(page: Page): Promise<void> {
  await page.getByRole('treeitem', { name: 'Kho' }).click();
  await page.keyboard.press('Meta+Shift+R');
  await expect(page.getByRole('region', { name: 'Requests to run' })).toBeVisible();
}

async function openList(page: Page): Promise<void> {
  await page.keyboard.press('Meta+k');
  await page.keyboard.type('collection runs');
  await page.getByRole('option', { name: /Show collection runs/ }).click();
}

test('double clicking the run button still runs only once', async ({
  openApp,
  workspace,
  server,
}) => {
  const id = await shop(workspace);
  await put(workspace, id, 'A', `${server.url}/books`);
  const page = await openApp();
  const count = async () => (await workspace.call('run.list')).length;
  await openSetup(page);
  await button(page, 'Run 1 request').dblclick();
  await expect(again(page)).toBeVisible();
  await page.waitForTimeout(500);
  expect(await count()).toBe(1);
  await again(page).dblclick();
  await expect.poll(count).toBe(2);
  await page.waitForTimeout(500);
  expect(await count()).toBe(2);
});

test('run, reach a failure, rerun that row without the mouse', async ({
  openApp,
  workspace,
  server,
}) => {
  const id = await shop(workspace);
  const fails = "pm.test('hỏng', () => pm.expect(1).to.eql(2))";
  for (const name of ['A', 'B', 'C']) {
    await put(workspace, id, name, `${server.url}/books`, name === 'B' ? fails : '');
  }
  const page = await openApp();
  await openSetup(page);
  await expect(page.getByRole('listbox', { name: 'Requests to run' })).toBeFocused();
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('Space');
  await page.keyboard.press('Meta+Shift+R');
  await expect(again(page)).toBeVisible();
  await expect(results(page)).toBeFocused();

  await page.getByRole('searchbox', { name: 'Search by request name' }).click();
  await page.keyboard.press('F8');
  await expect(results(page)).toBeFocused();
  const detail = page.getByRole('region', { name: 'Details of the selected row' });
  await expect(detail).toContainText('B');
  await page.keyboard.press('r');
  await expect(page.getByText('1/1 request')).toBeVisible();
  await expect(results(page)).toBeFocused();
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('Enter');
  await expect(page.getByRole('tab', { name: 'B', selected: true })).toBeVisible();
});

test('opening the run setup from the menu puts focus in the request list', async ({
  openApp,
  workspace,
  server,
}) => {
  const id = await shop(workspace);
  await put(workspace, id, 'A', `${server.url}/books`);
  const page = await openApp();
  await page.getByRole('treeitem', { name: 'Kho' }).click();
  await page.keyboard.press('Shift+F10');
  await page.getByRole('menuitem', { name: 'Run…' }).press('Enter');
  await expect(page.getByRole('listbox', { name: 'Requests to run' })).toBeFocused();
});

test("rerunning uses that run's environment although the app moved to another", async ({
  openApp,
  workspace,
  server,
}) => {
  const id = await shop(workspace);
  await put(workspace, id, 'A', `${server.url}/{{noi}}`);
  for (const [name, value] of [
    ['Try', 'thu'],
    ['Thật', 'that'],
  ] as const) {
    const scope = await workspace.add({ kind: 'environment', ...blankEnvironment(name) });
    await workspace.call('variables.set', { scope, name: 'noi', value, secret: false });
  }
  const page = await openApp();
  const use = async (name: string) => {
    await page.getByRole('button', { name: /^Environment: / }).click();
    const picker = page.getByRole('dialog', { name: 'Choose environment' });
    await picker.getByRole('button', { name, exact: true }).click();
    await expect(button(page, `Environment: ${name}`)).toBeVisible();
  };
  await use('Try');
  await openSetup(page);
  await button(page, 'Run 1 request').click();
  await expect(again(page)).toBeVisible();
  await use('Thật');
  await again(page).click();
  const paths = () => server.received.map(({ path }) => path);
  await expect.poll(paths).toEqual(['/thu', '/thu']);

  // To move to the new environment run from the configuration, and the comparison says clearly they differ.
  await expect(again(page)).toBeVisible();
  await page.getByRole('radio', { name: 'Setup' }).click();
  await button(page, 'Run 1 request').click();
  await expect.poll(paths).toEqual(['/thu', '/thu', '/that']);
  await expect(summary(page)).toContainText('in the Try environment');
});

test('a running run offers no delete; stop it then delete', async ({
  openApp,
  workspace,
  server,
}) => {
  const id = await shop(workspace);
  await put(workspace, id, 'Đợi', `${server.url}/slow?ms=30000`);
  const page = await openApp();
  await workspace.call('run.start', { targets: [id], config: blankConfig() });
  await openList(page);
  const run = page.getByRole('listbox', { name: 'Runs' }).getByRole('option');
  await run.click({ button: 'right' });
  await expect(page.getByRole('menuitem', { name: 'Show results' })).toBeVisible();
  await expect(page.getByRole('menuitem', { name: /Delete/ })).toHaveCount(0);
  await page.keyboard.press('Escape');
  await page.getByRole('listbox', { name: 'Runs' }).press('Delete');
  await expect(page.getByText('This run is still going. Stop it before deleting.')).toBeVisible();

  await run.click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Stop' }).click();
  await expect(run).toHaveAccessibleName(/Stopped/);
  await run.click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Delete 1 run' }).click();
  await expect(run).toHaveCount(0);
});

/** Drops a file in the middle of the window, as when dragging from outside. */
const drop = (page: Page, name: string, text: string) =>
  page.evaluate(
    ([name, text]) => {
      const dataTransfer = new DataTransfer();
      dataTransfer.items.add(new File([text ?? ''], name ?? '', { type: 'application/json' }));
      const target = document.querySelector('main') ?? document.body;
      for (const type of ['dragover', 'drop']) {
        const options = { bubbles: true, cancelable: true, dataTransfer };
        target.dispatchEvent(new DragEvent(type, options));
      }
    },
    [name, text],
  );

test('dragging a result file into the run page opens it; other files go to the import box', async ({
  openApp,
  workspace,
  server,
}) => {
  const id = await shop(workspace);
  await put(workspace, id, 'A', `${server.url}/books`);
  const page = await openApp();
  await openSetup(page);
  await button(page, 'Run 1 request').click();
  await expect(again(page)).toBeVisible();
  const [run] = await workspace.call('run.list');
  const path = join(workspace.path, 'ket-qua.json');
  await workspace.call('run.export', { run: run?.id ?? 0, format: 'json', path });

  await drop(page, 'ket-qua.json', await readFile(path, 'utf8'));
  await expect.poll(async () => (await workspace.call('run.list')).length).toBe(2);
  await expect(page.getByRole('tab', { name: 'Run Kho' })).toHaveCount(2);
  await expect(results(page).getByRole('option', { name: 'Passed, A, 200' })).toBeVisible();

  const schema = 'https://schema.getpostman.com/json/collection/v2.1.0/collection.json';
  await drop(page, 'cu.json', JSON.stringify({ info: { name: 'Cũ', schema }, item: [] }));
  await expect(page.getByRole('dialog')).toContainText('Cũ');
});

test('an overtyped number is kept within the runnable range', async ({
  openApp,
  workspace,
  server,
}) => {
  const id = await shop(workspace);
  await put(workspace, id, 'A', `${server.url}/books`);
  const page = await openApp();
  await openSetup(page);
  for (const name of ['Delay between requests', 'Wait between']) {
    await page.getByLabel(name).fill('99999999999');
    await expect(page.getByLabel(name)).toHaveValue('3600000');
  }
  await button(page, 'Run 1 request').click();
  await expect(again(page)).toBeVisible();
});

test('a very long name does not push figures out', async ({ openApp, workspace, server }) => {
  const id = await workspace.add({ kind: 'collection', ...blankCollection('Kho dài '.repeat(30)) });
  await put(workspace, id, 'Tên rất dài '.repeat(20), `${server.url}/books`);
  const page = await openApp();
  await openSetup(page);
  await button(page, 'Run 1 request').click();
  await expect(again(page)).toBeVisible();
  const wide = await summary(page).evaluate((box) => box.scrollWidth - box.clientWidth);
  expect(wide).toBe(0);
  const icon = page.getByRole('tab', { name: /^(No tests|All passed)?\s*Run Kho/ });
  expect((await icon.locator('svg').first().boundingBox())?.width).toBe(14);
});

test('F8 scrolls the failed row fully into view, and a narrow window keeps every button', async ({
  openApp,
  workspace,
  server,
}) => {
  const id = await shop(workspace);
  for (let at = 0; at < 30; at += 1) {
    const test = at === 25 ? "pm.test('hỏng', () => pm.expect(1).to.eql(2))" : '';
    await put(workspace, id, `R${at}`, `${server.url}/books`, test);
  }
  const page = await openApp();
  await page.setViewportSize({ width: 880, height: 700 });
  await openSetup(page);
  await button(page, 'Run 30 requests').click();
  await expect(again(page)).toBeVisible();
  await page.keyboard.press('F8');
  const row = results(page).getByRole('option', { name: /R25/ });
  await expect(row).toBeVisible();
  const bottom = async (what: Locator) => {
    const box = await what.boundingBox();
    return (box?.y ?? 0) + (box?.height ?? 0);
  };
  await expect
    .poll(async () => (await bottom(results(page))) - (await bottom(row)))
    .toBeGreaterThanOrEqual(0);
  const detail = page.getByRole('region', { name: 'Details of the selected row' });
  expect(await detail.evaluate((box) => box.scrollWidth - box.clientWidth)).toBe(0);
});

test('pressing Stop, closing details or deleting keeps focus on the list', async ({
  openApp,
  workspace,
  server,
}) => {
  const id = await shop(workspace);
  await put(workspace, id, 'Nhanh', `${server.url}/books`);
  await put(workspace, id, 'Đợi', `${server.url}/slow?ms=30000`);
  const page = await openApp();
  await openSetup(page);
  await button(page, 'Run 2 requests').click();
  await expect(results(page)).toBeVisible();
  await button(page, 'Stop').click();
  await expect(again(page)).toBeVisible();
  await expect(results(page)).toBeFocused();
  await page.keyboard.press('ArrowDown');
  await button(page, 'Back to the summary').click();
  await expect(results(page)).toBeFocused();

  await openList(page);
  const list = page.getByRole('listbox', { name: 'Runs' });
  await workspace.call('run.start', { targets: [id], config: blankConfig() });
  await expect(list.getByRole('option')).toHaveCount(2);
  await expect(list).toBeFocused();
  await page.keyboard.press('End');
  await page.keyboard.press('Space');
  await button(page, 'Delete').click();
  await expect(list.getByRole('option')).toHaveCount(1);
  await expect(list).toBeFocused();
});

test('the mark under the time chart sits at the end of its interval', async ({
  openApp,
  workspace,
  server,
}) => {
  const id = await shop(workspace);
  await put(workspace, id, 'Nhanh', `${server.url}/books`);
  const page = await openApp();
  await openSetup(page);
  await button(page, 'Run 1 request').click();
  const column = page
    .getByRole('list', { name: 'Response time distribution' })
    .locator('li')
    .first();
  const [bar, mark] = await Promise.all([
    column.boundingBox(),
    column.getByText('50 ms').boundingBox(),
  ]);
  const end = (box: typeof bar) => (box ? box.x + box.width : 0);
  expect(Math.abs(end(bar) - end(mark))).toBeLessThan(1);
});
