import { execFile } from 'node:child_process';
import { readFile, writeFile } from 'node:fs/promises';
import { dirname, join } from 'node:path';
import { promisify } from 'node:util';
import type { Page } from '@playwright/test';
import { blankConfig } from '../../src/features/runner/config';
import { blankCollection, blankField, blankRequest } from '../../src/state/blank';
import { expect, type TestWorkspace, test } from './app';

const row = (page: Page, name: string | RegExp) =>
  page.getByRole('listbox', { name: 'Results by request' }).getByRole('option', { name });
const button = (page: Page, name: string | RegExp) =>
  page.getByRole('button', { name, exact: typeof name === 'string' }).filter({ visible: true });
/** The command line is built in the same place as the engine. */
const program = join(
  dirname(process.env.S1POST_BRIDGE_BIN ?? join(import.meta.dirname, '../../../target/debug/x')),
  's1post',
);
const ended = (page: Page) => expect(button(page, 'Rerun')).toBeVisible({ timeout: 20_000 });

/** This test fails at exactly the second data row. */
const STRICT = "pm.test('Tên không quá dài', () => pm.expect(ten.length).to.be.below(9));";
const script = (check: string) => `const ten = pm.iterationData.get('ten');\n${check}`;

async function fillShop({ add, path }: TestWorkspace, server: string) {
  const shop = await add({ kind: 'collection', ...blankCollection('Kho sách') });
  const find = await add(
    {
      kind: 'request',
      ...blankRequest({
        name: 'Tìm sách',
        url: `${server}/echo`,
        params: [blankField({ name: 'ten', value: '{{ten}}' })],
        tags: ['nhanh'],
        scripts: { beforeRequest: '', afterResponse: script(STRICT) },
      }),
    },
    { parent: shop },
  );
  await add(
    { kind: 'request', ...blankRequest({ name: 'Xem kho', url: `${server}/books` }) },
    { parent: shop },
  );
  await writeFile(join(path, 'sach.csv'), 'ten\nSố đỏ\nDế Mèn phiêu lưu ký\nTắt đèn\n');
  return { shop, find };
}

/** The file picker is the system's, so preset the configuration as the user last chose. */
const prepare = ({ call }: TestWorkspace, id: string, change: Parameters<typeof blankConfig>[0]) =>
  call('state.set', {
    key: `run ${id}`,
    value: { targets: [id], config: blankConfig(change), shown: null, view: 'setup' },
    app: false,
  });

async function openSetup(page: Page, name: string): Promise<void> {
  await page.getByRole('treeitem', { name }).click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Run…' }).click();
  await expect(page.getByRole('region', { name: 'Requests to run' })).toBeVisible();
}

test('three iterations from a CSV: see the failing row, fix the test and rerun just it', async ({
  openApp,
  workspace,
  server,
}) => {
  const { shop } = await fillShop(workspace, server.url);
  await prepare(workspace, shop, { data: 'sach.csv' });
  const page = await openApp();
  await openSetup(page, 'Kho sách');
  await expect(page.getByRole('cell', { name: 'Dế Mèn phiêu lưu ký' })).toBeVisible();
  await expect(page.getByText('Runs 3 iterations, one per row.')).toBeVisible();
  await button(page, 'Run 2 requests').click();
  await ended(page);
  await expect(page.getByText('6/6 request')).toBeVisible();

  await page.keyboard.press('F8');
  const detail = page.getByRole('region', { name: 'Details of the selected row' });
  await expect(detail).toContainText('Iteration 2');
  await expect(detail).toContainText('Tên không quá dài');
  await detail.getByRole('button', { name: 'Tìm sách, line 2' }).click();
  await expect(page.locator('.cm-content').filter({ hasText: 'pm.test' })).toBeFocused();
  await page.keyboard.press('Meta+a');
  await page.keyboard.insertText(script(STRICT.replace('below(9)', 'below(30)')));

  await page.getByRole('tab', { name: 'Run Kho sách' }).click();
  await button(page, 'Rerun 1 failed').click();
  // The run reads the file's content, so just edited tests must be saved first.
  await page.getByRole('dialog').getByRole('button', { name: 'Save and continue' }).click();
  await expect(page.getByText('1/1 request')).toBeVisible();
  await expect(row(page, 'Passed, Tìm sách, 200')).toBeVisible();
  await expect(page.getByText('1 newly fixed')).toBeVisible();
  const sent = server.received.filter(({ path }) => path.startsWith('/echo'));
  expect(sent.map(({ path }) => decodeURIComponent(path)).at(-1)).toBe(
    '/echo?ten=Dế Mèn phiêu lưu ký',
  );
  expect(sent).toHaveLength(4);
});

test('stopped midway, what ran stays viewable, still there after reopening the app', async ({
  openApp,
  workspace,
  server,
}) => {
  const shop = await workspace.add({ kind: 'collection', ...blankCollection('Chậm') });
  await workspace.add(
    { kind: 'request', ...blankRequest({ name: 'Nhanh', url: `${server.url}/books` }) },
    { parent: shop },
  );
  await workspace.add(
    { kind: 'request', ...blankRequest({ name: 'Đợi lâu', url: `${server.url}/slow?ms=30000` }) },
    { parent: shop },
  );
  let page = await openApp();
  await openSetup(page, 'Chậm');
  await button(page, 'Run 2 requests').click();
  await expect(row(page, /Passed, Nhanh/)).toBeVisible();
  await expect(page.getByText('Running Đợi lâu')).toBeVisible();
  // Closing the tab while running asks, and running in the background still shows in the status bar.
  await page.keyboard.press('Meta+w');
  await page.getByRole('dialog').getByRole('button', { name: 'Keep running' }).click();
  await page
    .getByRole('contentinfo')
    .getByRole('button', { name: /Running 1\/2/ })
    .click();
  await button(page, 'Stop').click();
  await ended(page);
  await expect(page.getByText('Stopped')).toBeVisible();
  await expect(row(page, /Passed, Nhanh/)).toBeVisible();

  page = await openApp();
  await page.getByRole('treeitem', { name: 'Chậm' }).dblclick();
  await page.getByRole('tab', { name: 'Runs' }).click();
  await page.getByRole('option', { name: /Stopped/ }).click();
  await expect(row(page, /Passed, Nhanh/)).toBeVisible();
});

test("picking a tag runs only tagged requests, and four iterations at once keep each one's data", async ({
  openApp,
  workspace,
  server,
}) => {
  const { shop, find } = await fillShop(workspace, server.url);
  const names = Array.from({ length: 24 }, (_, index) => `sách-${index}`);
  await writeFile(join(workspace.path, 'nhieu.csv'), `ten\n${names.join('\n')}\n`);
  const { doc, revision } = await workspace.call('item.read', { id: find });
  if (doc.kind !== 'request') throw new Error('phải là requests');
  const check =
    "pm.test('Đúng tên của vòng này', () => pm.expect(pm.response.json().url).to.include(encodeURIComponent(ten)));";
  await workspace.call('item.save', {
    id: find,
    revision,
    doc: { ...doc, scripts: { beforeRequest: '', afterResponse: script(check) } },
  });
  await prepare(workspace, shop, { data: 'nhieu.csv', threads: 4 });
  const page = await openApp();
  await openSetup(page, 'Kho sách');
  // The outer box already draws the focus ring; the inner input does not draw a second one.
  const tag = page.getByRole('textbox', { name: 'Add tag' }).filter({ visible: true });
  await tag.focus();
  await expect(tag).toHaveCSS('outline-style', 'none');
  await expect(tag.locator('..')).toHaveCSS('outline-style', 'solid');
  await button(page, 'Tags').click();
  await page
    .getByRole('menuitemcheckbox', { name: /nhanh/ })
    .or(page.getByRole('menuitem', { name: /nhanh/ }))
    .first()
    .click();
  await page.keyboard.press('Escape');
  await button(page, 'Run 1 request').click();
  await ended(page);
  await expect(page.getByText('All passed')).toBeVisible();
  await expect(page.getByText('24/24 request')).toBeVisible();
  const paths = server.received.map(({ path }) => decodeURIComponent(path)).toSorted();
  expect(paths).toEqual(names.map((name) => `/echo?ten=${name}`).toSorted());
});

test('save a run into the collection, and the CI command gives the same result', async ({
  bridge,
  openApp,
  workspace,
  server,
}) => {
  const { shop } = await fillShop(workspace, server.url);
  await prepare(workspace, shop, { data: 'sach.csv' });
  const page = await openApp();
  await openSetup(page, 'Kho sách');
  await button(page, 'Saved configurations').click();
  await page.getByRole('menuitem', { name: 'Save as new…' }).click();
  await page.getByRole('dialog').getByRole('textbox', { name: 'Name' }).fill('Mỗi đêm');
  await page.getByRole('dialog').getByRole('button', { name: 'Save', exact: true }).click();
  await expect(button(page, 'Mỗi đêm')).toBeVisible();
  const saved = await workspace.call('item.read', { id: shop });
  expect(saved.doc).toMatchObject({ runs: [{ name: 'Mỗi đêm', data: 'sach.csv' }] });

  await button(page, 'Command for CI').click();
  const command = await page.getByRole('dialog').locator('pre').textContent();
  const report = join(workspace.path, 'ket-qua.json');
  const run = promisify(execFile)(
    '/bin/sh',
    ['-c', `s1post() { "${program}" "$@"; }; ${command} --report json=${report}`],
    // Without this line the command would open the real vault in the home folder of whoever runs the test.
    { cwd: workspace.path, env: { ...process.env, S1POST_DATA: join(bridge.folder, 'data') } },
  );
  // With failed tests the command line must exit non-zero, or CI does not know.
  await expect(run).rejects.toMatchObject({ code: 1 });
  await page.keyboard.press('Escape');

  await button(page, 'Run 2 requests').click();
  await ended(page);
  await expect(page.getByText('1 request failed', { exact: true })).toBeVisible();
  const { run: result } = JSON.parse(await readFile(report, 'utf8'));
  expect(result.stats.requests).toMatchObject({ total: 6, failed: 0 });
  expect(result.stats.assertions).toMatchObject({ total: 3, failed: 1 });
});

test('export and reopen: JUnit has the right failure, JSON imports back as a run', async ({
  openApp,
  workspace,
  server,
}) => {
  const { shop } = await fillShop(workspace, server.url);
  const { id } = await workspace.call('run.start', {
    targets: [shop],
    config: blankConfig({ data: 'sach.csv' }),
  });
  await expect
    .poll(async () => (await workspace.call('run.open', { run: id })).entry.state)
    .toBe('completed');
  const junit = join(workspace.path, 'ket-qua.xml');
  const json = join(workspace.path, 'ket-qua.json');
  await workspace.call('run.export', { run: id, format: 'junit', path: junit });
  await workspace.call('run.export', { run: id, format: 'json', path: json });
  const xml = await readFile(junit, 'utf8');
  expect(xml.match(/<failure/g)).toHaveLength(1);
  expect(xml).toContain('Tên không quá dài');

  await workspace.call('run.import', { path: json });
  const page = await openApp();
  await page.getByRole('treeitem', { name: 'Kho sách' }).dblclick();
  await page.keyboard.press('Meta+k');
  await page.keyboard.type('Show collection runs');
  await page.keyboard.press('Enter');
  const runs = page.getByRole('listbox', { name: 'Runs' }).getByRole('option');
  await expect(runs).toHaveCount(2);
  await runs.first().getByRole('checkbox').click();
  await button(page, 'Delete').click();
  await expect(runs).toHaveCount(1);
  await button(page, 'Undo').click();
  await expect(runs).toHaveCount(2);
});

test('fix a test and rerun it on the old response without sending again', async ({
  openApp,
  workspace,
  server,
}) => {
  await fillShop(workspace, server.url);
  const page = await openApp();
  await page.getByRole('treeitem', { name: 'Kho sách' }).click();
  await page.getByRole('treeitem', { name: 'Xem kho' }).dblclick();
  await page.keyboard.press('Meta+Enter');
  await expect(page.getByText('200 OK')).toBeVisible();
  const response = page.getByRole('tablist', { name: 'Response sections' });
  await response.getByRole('tab', { name: 'Test results' }).click();
  await button(page, 'Write a script instead').click();
  await page.locator('.cm-content').filter({ visible: true }).last().click();
  await page.keyboard.press('Meta+a');
  await page.keyboard.insertText(
    "pm.test('Có 24 cuốn', () => pm.expect(pm.response.json().total).to.eql(24));",
  );
  await button(page, 'Rerun tests').first().click();
  await expect(page.getByText('Tests rerun: 1/1 passed')).toBeVisible();
  await expect(page.getByText('Có 24 cuốn').last()).toBeVisible();
  expect(server.received).toHaveLength(1);
});

test('reorder by keys and drag, run several selected items, run now as last time', async ({
  openApp,
  workspace,
  server,
}) => {
  const add = async (parent: string, ...names: string[]) => {
    for (const name of names) {
      const doc = blankRequest({ name, url: `${server.url}/${name}` });
      await workspace.add({ kind: 'request', ...doc }, { parent });
    }
  };
  const first = await workspace.add({ kind: 'collection', ...blankCollection('Một') });
  const second = await workspace.add({ kind: 'collection', ...blankCollection('Hai') });
  await add(first, 'a', 'b', 'c');
  await add(second, 'd');
  const paths = () => server.received.splice(0).map(({ path }) => path.slice(1));
  const page = await openApp();

  await openSetup(page, 'Một');
  const list = page.getByRole('listbox', { name: 'Requests to run' });
  await list.getByRole('option', { name: 'GET c' }).click();
  await page.keyboard.press('Alt+ArrowUp');
  await page.keyboard.press('Alt+ArrowUp');
  await expect(list.getByRole('option').first()).toHaveAccessibleName('GET c');
  await list
    .getByRole('option', { name: 'GET a' })
    .dragTo(list.getByRole('option', { name: 'GET b' }), {
      targetPosition: { x: 60, y: 24 },
    });
  await expect(list.getByRole('option').last()).toHaveAccessibleName('GET a');
  await button(page, 'Run 3 requests').click();
  await ended(page);
  expect(paths()).toEqual(['c', 'b', 'a']);

  // "Run now" follows the order of the previous run.
  await page.getByRole('treeitem', { name: 'Một' }).dblclick();
  await button(page, 'Run').click({ modifiers: ['Alt'] });
  await expect(page.getByText('3/3 request')).toBeVisible();
  await expect.poll(() => server.received.length).toBe(3);
  expect(paths()).toEqual(['c', 'b', 'a']);

  await page.getByRole('treeitem', { name: 'Một' }).click();
  await page.getByRole('treeitem', { name: 'Hai' }).click({ modifiers: ['Meta'] });
  await page.keyboard.press('Meta+Shift+R');
  await button(page, 'Run 4 requests').click();
  await ended(page);
  // The collection earlier in the tree runs first, and reordering while running Một alone does not leak.
  expect(paths()).toEqual(['a', 'b', 'c', 'd']);
});
