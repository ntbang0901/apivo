import { execFile } from 'node:child_process';
import { copyFile, mkdir, readFile, rm, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import { promisify } from 'node:util';
import type { Locator, Page } from '@playwright/test';
import type { DatasetDoc } from '../../src/engine/api';
import { blankCollection, blankRequest } from '../../src/state/blank';
import { expect, type TestWorkspace, test } from './app';
import { commandLine } from './bridge';

/**
 * Datasets: files become tables, queried with SQL, used as run data, read from scripts and the command line.
 */

const SHEETS = join(import.meta.dirname, '../../../crates/dataset/tests/data/sales.xlsx');

/** windows-1258 writes tone marks as separate bytes after the vowel. */
const VIETNAMESE: Record<string, number> = {
  đ: 0xf0,
  Đ: 0xd0,
  ă: 0xe3,
  â: 0xe2,
  ê: 0xea,
  ô: 0xf4,
  ơ: 0xf5,
  ư: 0xfd,
  '\u0300': 0xcc,
  '\u0301': 0xec,
  '\u0303': 0xde,
  '\u0309': 0xd2,
  '\u0323': 0xf2,
};

function windows1258(text: string): number[] {
  return [...text].flatMap((char) => {
    const parts = [...char.normalize('NFD')];
    const tones = parts.filter((part) => '\u0300\u0301\u0303\u0309\u0323'.includes(part));
    const base = parts
      .filter((part) => !tones.includes(part))
      .join('')
      .normalize('NFC');
    return [base, ...tones].map((part) => VIETNAMESE[part] ?? part.charCodeAt(0));
  });
}

const button = (page: Page, name: string | RegExp) =>
  page.getByRole('button', { name, exact: typeof name === 'string' }).filter({ visible: true });
const grid = (page: Page) => page.getByRole('grid').filter({ visible: true });
const dialog = (page: Page) => page.getByRole('dialog').last();
const rail = (page: Page) => page.getByRole('button', { name: 'Data', exact: true }).first();
const sql = (page: Page) =>
  page.getByRole('textbox', { name: 'SQL query' }).filter({ visible: true });
const part = (page: Page, name: string | RegExp) =>
  page.locator('nav').getByRole('button', { name, exact: typeof name === 'string' });

/** Drops a file from outside into the window, like dragging from a file manager. */
async function drop(page: Page, name: string, bytes: number[]): Promise<void> {
  const data = await page.evaluateHandle(
    ([name, bytes]) => {
      const transfer = new DataTransfer();
      transfer.items.add(new File([new Uint8Array(bytes as number[])], name as string));
      return transfer;
    },
    [name, bytes] as const,
  );
  const place = page.locator('[role="tabpanel"], [role="tablist"]').first();
  await place.dispatchEvent('dragover', { dataTransfer: data });
  await expect(page.getByText('Drop data files here')).toBeVisible();
  await place.dispatchEvent('drop', { dataTransfer: data });
}

async function run(page: Page, query: string): Promise<void> {
  await sql(page).fill(query);
  await button(page, 'Run').click();
}

/** A sample dataset of 100 customers, with the view `London customers`. */
async function sample({ call }: TestWorkspace): Promise<string> {
  return (await call('dataset.sample', {})).id;
}

async function read(workspace: TestWorkspace, id: string) {
  const item = await workspace.call('item.read', { id });
  return { ...item, doc: item.doc as DatasetDoc & { kind: 'dataset' } };
}

/** A dataset with one source from a file in `datasets/files`. */
async function dataset(
  workspace: TestWorkspace,
  name: string,
  file: string,
  text: string,
  views: [string, string][] = [],
): Promise<string> {
  await mkdir(join(workspace.path, 'datasets/files'), { recursive: true });
  await writeFile(join(workspace.path, 'datasets/files', file), text);
  const source = file.replace(/\..*$/, '');
  return workspace.add({
    kind: 'dataset',
    name,
    description: '',
    sources: [{ id: 's1', name: source, kind: 'file', path: `datasets/files/${file}` }],
    views: views.map(([name, query], at) => ({ id: `v${at}`, name, description: '', query })),
  });
}

async function openDataset(page: Page, name: string): Promise<void> {
  // Pressing an open section's header again collapses it.
  if ((await rail(page).getAttribute('aria-expanded')) !== 'true') await rail(page).click();
  await page.getByRole('button', { name, exact: true }).first().click();
}

test('drag in a windows-1258 CSV, join an Excel sheet, sort, filter and export', async ({
  openApp,
  workspace,
}) => {
  const page = await openApp();
  await rail(page).click();
  const csv = 'mã;tên;thành phố\n007;Nguyễn Hà;Huế\n008;Trần Bình;Đà Nẵng\n009;Lê Chi;Huế\n';
  await drop(page, 'khach.csv', windows1258(csv));
  const preview = dialog(page).getByRole('table');
  await expect(preview).toContainText('Nguyễn Hà');
  await expect(preview).toContainText('007');
  await dialog(page).getByRole('button', { name: 'Create dataset' }).click();
  await expect(grid(page)).toContainText('Trần Bình');

  await drop(page, 'sales.xlsx', [...(await readFile(SHEETS))]);
  await expect(dialog(page).getByRole('table')).toContainText('1500');
  await dialog(page).getByRole('button', { name: 'Add source' }).click();
  await expect(part(page, 'sales')).toBeVisible();

  await button(page, 'New SQL query').click();
  await run(
    page,
    'SELECT k."mã", k."tên", s.tien FROM khach k JOIN sales s ON s."mã" = k."mã" ORDER BY k."mã"',
  );
  await expect(grid(page)).toContainText('Nguyễn Hà');
  await expect(grid(page)).toContainText('007');
  await expect(page.getByText('2 rows', { exact: true })).toBeVisible();
  await button(page, 'Save as new view').click();
  await dialog(page).getByRole('textbox').fill('tiền theo khách');
  await dialog(page).getByRole('textbox').press('Enter');
  await expect(part(page, 'tiền theo khách')).toBeVisible();

  const first = grid(page).getByRole('row').nth(1);
  await expect(first).toContainText('007');
  await grid(page).getByRole('columnheader', { name: /tien/ }).getByRole('button').click();
  await expect(first).toContainText('008');
  await page.getByRole('searchbox', { name: 'Filter rows' }).filter({ visible: true }).fill('Bình');
  await expect(page.getByText('1 of 2 rows')).toBeVisible();

  const out = join(workspace.path, '..', 'tien.csv');
  await button(page, 'Export…').click();
  await page.getByRole('menuitem', { name: 'CSV', exact: true }).click();
  await dialog(page).getByRole('textbox').fill(out);
  await dialog(page).getByRole('textbox').press('Enter');
  await expect(page.getByText('Exported 2 rows')).toBeVisible();
  const written = (await readFile(out, 'utf8')).replace(/^\uFEFF/, '').split(/\r?\n/);
  expect(written.slice(0, 3)).toEqual(['mã,tên,tien', '007,Nguyễn Hà,1500', '008,Trần Bình,2.5']);
});

test('one view row per iteration, running out rows the chosen way, even four iterations at once', async ({
  openApp,
  workspace,
  server,
}) => {
  const shop = await workspace.add({ kind: 'collection', ...blankCollection('Kho') });
  await workspace.add(
    {
      kind: 'request',
      ...blankRequest({
        name: 'Gửi khách',
        url: `${server.url}/echo?vong={{vong}}&ma={{ma}}`,
        scripts: {
          beforeRequest: "pm.variables.set('vong', pm.info.iteration)",
          afterResponse: '',
        },
      }),
    },
    { parent: shop },
  );
  const csv = join(workspace.path, '..', 'ba khach.csv');
  await writeFile(csv, 'ma,ten\n007,An\n008,Bình\n009,Chi\n');
  const page = await openApp();
  await page.getByRole('treeitem', { name: 'Kho' }).click();
  await page.keyboard.press('Meta+Shift+R');
  await page.getByRole('combobox', { name: 'Data for each iteration' }).click();
  await page.getByRole('option', { name: 'Dataset' }).click();
  await button(page, 'Add file…').click();
  await dialog(page).getByRole('textbox').fill(csv);
  await dialog(page).getByRole('textbox').press('Enter');
  await dialog(page).getByRole('button', { name: 'Create dataset' }).click();
  await expect(page.getByRole('region', { name: 'First rows of the view' })).toContainText('009');
  const them = join(workspace.path, '..', 'them.csv');
  await writeFile(them, 'ma,ten\n101,Dũng\n');
  await button(page, 'Add a file to this dataset').click();
  await dialog(page).getByRole('textbox').fill(them);
  await dialog(page).getByRole('textbox').press('Enter');
  await dialog(page).getByRole('button', { name: 'Add source' }).click();
  const view = page.getByRole('combobox', { name: 'View used as data' });
  await expect(view).toContainText('ba khach / All rows of them');
  await view.click();
  await page.getByRole('option', { name: 'ba khach / All rows', exact: true }).click();
  await page.getByRole('textbox', { name: 'Iterations', exact: true }).fill('5');

  /** The customer codes each iteration sent, in iteration order. */
  const sent = async (mode: string, button_: Locator, laps: number) => {
    await page.getByRole('combobox', { name: 'More iterations than rows' }).click();
    await page.getByRole('option', { name: mode }).click();
    server.received.length = 0;
    await button_.click();
    await expect.poll(() => server.received.length).toBe(laps);
    await page.waitForTimeout(300);
    const seen = server.received.map((one) => new URL(one.path, server.url).searchParams);
    seen.sort((a, b) => Number(a.get('vong')) - Number(b.get('vong')));
    expect(seen.map((one) => Number(one.get('vong')))).toEqual([...Array(laps).keys()]);
    return seen.map((one) => one.get('ma'));
  };
  const start = button(page, /^Run 1 request/);
  const back = () => page.getByRole('radio', { name: 'Setup' }).click();
  expect(await sent('Reuse the last row', start, 5)).toEqual(['007', '008', '009', '009', '009']);
  await back();
  expect(await sent('Back to the first row', start, 5)).toEqual([
    '007',
    '008',
    '009',
    '007',
    '008',
  ]);
  await back();
  expect(await sent('Stop when rows run out', start, 3)).toEqual(['007', '008', '009']);
  await back();
  await page.getByRole('textbox', { name: 'Iterations', exact: true }).fill('12');
  await page.getByRole('textbox', { name: 'Iterations at the same time' }).fill('4');
  const looped = await sent('Back to the first row', start, 12);
  expect(looped).toEqual(Array.from({ length: 12 }, (_, at) => ['007', '008', '009'][at % 3]));
});

test('a post-response script queries a dataset with values from the response, even for a single send', async ({
  openApp,
  workspace,
  server,
}) => {
  await sample(workspace);
  const shop = await workspace.add({ kind: 'collection', ...blankCollection('Kho') });
  const script = [
    "const tp = decodeURIComponent(pm.response.json().url.split('tp=')[1]);",
    "const khach = pm.datasets('Sample customers');",
    "const dem = await khach.executeQuery('SELECT count(*) AS n FROM customers WHERE city = ?', [tp]);",
    'const [{ n }] = await dem.toArray();',
    "const view = await khach.executeView(pm.variables.replaceIn('{{London customers}}'));",
    'const dong = await view.toArray();',
    "pm.test('view và câu khớp nhau', () => {",
    '  pm.expect(n).to.be.above(0);',
    '  pm.expect(dong.length).to.eql(n);',
    '});',
    "const tat = await khach.executeQuery('SELECT name FROM customers');",
    'let xem = 0;',
    'for await (const row of tat.rows) {',
    '  xem += 1;',
    '  if (xem === 3) break;',
    '}',
    "pm.test('dừng sớm', () => pm.expect(xem).to.eql(3));",
  ].join('\n');
  await workspace.add(
    {
      kind: 'request',
      ...blankRequest({
        name: 'Hỏi khách',
        url: `${server.url}/echo?tp=London`,
        scripts: { beforeRequest: '', afterResponse: script },
      }),
    },
    { parent: shop },
  );
  const page = await openApp();
  await page.getByRole('treeitem', { name: 'Kho' }).click();
  await page.keyboard.press('ArrowRight');
  await page.getByRole('treeitem', { name: /Hỏi khách/ }).click();
  await button(page, 'Send').click();
  await page
    .getByRole('tab', { name: /^Test results/ })
    .filter({ visible: true })
    .click();
  await expect(
    page.getByRole('tab', { name: 'Test results 2/2' }).filter({ visible: true }),
  ).toBeVisible();
  await expect(page.getByText('view và câu khớp nhau')).toBeVisible();
  await expect(page.getByText('dừng sớm')).toBeVisible();

  await button(page, 'Console').click();
  await expect(page.getByText(/SELECT count\(\*\) AS n FROM customers/).first()).toBeVisible();

  await page.getByRole('treeitem', { name: 'Kho' }).click();
  await page.keyboard.press('Meta+Shift+R');
  await button(page, 'Run 1 request').click();
  await expect(page.getByRole('region', { name: 'Summary' })).toContainText('2');
  await expect(page.getByText(/request failed/)).toHaveCount(0);
});

test('an edited or missing data file, broken YAML and a renamed source all show at once', async ({
  openApp,
  workspace,
}) => {
  const id = await dataset(workspace, 'Kho', 'kho.csv', 'ma,ten\n1,Bút bi\n', [
    ['Keep all', 'SELECT ten FROM kho'],
  ]);
  const data = join(workspace.path, 'datasets/files/kho.csv');
  const page = await openApp();
  await openDataset(page, 'Kho');
  await expect(grid(page)).toContainText('Bút bi');

  await writeFile(data, 'ma,ten\n1,Thước kẻ\n');
  await expect(grid(page)).toContainText('Thước kẻ');

  await rm(data);
  await expect(page.getByText(/file datasets\/files\/kho\.csv not found/i).first()).toBeVisible();
  await writeFile(data, 'ma,ten\n1,Cục tẩy\n');
  await expect(grid(page)).toContainText('Cục tẩy');

  const yaml = join(workspace.path, 'datasets/kho.yaml');
  const good = await readFile(yaml, 'utf8');
  await writeFile(yaml, `${good}views: [\n`);
  const where = new RegExp(`kho\\.yaml:${good.split('\n').length}\\b`);
  await expect(page.getByText(where)).toBeVisible();
  await writeFile(yaml, good);
  await expect(page.getByText(where)).toHaveCount(0);

  const name = page.getByRole('textbox', { name: 'Table name in SQL' });
  await name.fill('hang_hoa');
  await name.press('Enter');
  await expect
    .poll(async () => (await read(workspace, id)).doc.views[0]?.query)
    .toBe('SELECT ten FROM hang_hoa');
  await part(page, 'Keep all').click();
  await button(page, 'Run').click();
  await expect(grid(page)).toContainText('Cục tẩy');
});

test('replacing the file of a working source copies an outside file into the workspace', async ({
  openApp,
  workspace,
}) => {
  const id = await dataset(workspace, 'Kho', 'kho.csv', 'ten\nBút bi\n');
  const outside = join(workspace.path, '..', 'kho moi.csv');
  await writeFile(outside, 'ten\nCục tẩy\n');
  const page = await openApp();
  await openDataset(page, 'Kho');
  await expect(grid(page)).toContainText('Bút bi');

  await button(page, 'Replace file…').click();
  const asked = dialog(page).getByRole('textbox').first();
  await asked.fill(outside);
  await asked.press('Enter');

  await expect(grid(page)).toContainText('Cục tẩy');
  expect((await read(workspace, id)).doc.sources[0]?.path).toBe('datasets/files/kho moi.csv');
});

test('a data-changing query is refused, and variable values are only values', async ({
  openApp,
  workspace,
}) => {
  await dataset(workspace, 'Kho', 'kho.csv', 'ma,ten\n1,Bút bi\n2,Thước\n');
  const globals = await workspace.call('item.read', { id: 'globals' });
  const doc = globals.doc as typeof globals.doc & { variables: unknown[] };
  doc.variables = [{ name: 'xau', value: "'; DROP TABLE kho --" }];
  await workspace.call('item.save', { id: 'globals', doc, revision: globals.revision });
  const page = await openApp();
  await openDataset(page, 'Kho');
  await button(page, 'New SQL query').click();
  const refused = async (query: string, said: RegExp) => {
    await run(page, query);
    await expect(
      page.getByRole('alert').or(page.getByRole('status')).filter({ hasText: said }).first(),
    ).toBeVisible();
  };
  await refused('DELETE FROM kho', /read-only/);
  await refused("ATTACH DATABASE 'x.db' AS x", /read-only|not allowed/);
  await refused('SELECT 1; DROP TABLE kho', /one SQL statement/);
  await expect(readFile(join(workspace.path, 'x.db'))).rejects.toThrow();

  await run(page, 'SELECT count(*) AS so FROM kho WHERE ten = {{xau}}');
  await expect(grid(page).getByRole('gridcell')).toHaveText(['0']);
  await run(page, "SELECT '{{xau}}' AS chu, count(*) AS so FROM kho");
  await expect(grid(page)).toContainText("'; DROP TABLE kho --");
  await run(page, 'SELECT count(*) AS so FROM kho');
  await expect(grid(page).getByRole('gridcell')).toHaveText(['2']);
});

/** A CSV of `count` customers, every row different. */
const many = (count: number) =>
  `ma,ten,thanh_pho,diem,ghi_chu\n${Array.from(
    { length: count },
    (_, at) => `${at + 1},Khách ${at + 1},Huế,${at % 100},"dòng số ${at + 1} của file lớn"`,
  ).join('\n')}\n`;

test('a 200,000 row file shows at once, scrolls to the last row, and can be cancelled while loading', async ({
  openApp,
  workspace,
}) => {
  test.setTimeout(120_000);
  await dataset(workspace, 'Lớn', 'lon.csv', many(200_000));
  await dataset(workspace, 'Rất lớn', 'rat_lon.csv', many(1_000_000));
  const page = await openApp();

  const timed = async (what: string, act: () => Promise<unknown>, seen: Locator) => {
    const start = Date.now();
    await act();
    await expect(seen).toBeVisible({ timeout: 60_000 });
    const spent = Date.now() - start;
    test.info().annotations.push({ type: what, description: `${spent} ms` });
    return spent;
  };
  const cell = (name: string) => grid(page).getByRole('gridcell', { name, exact: true });
  const early = page.getByRole('cell', { name: 'Khách 1', exact: true });
  await timed(
    '200.000 dòng, lần đầu',
    () => openDataset(page, 'Lớn'),
    early.or(cell('Khách 1')).first(),
  );
  await expect(page.getByText('200,000 rows', { exact: true })).toBeVisible({ timeout: 30_000 });
  await cell('Khách 1').click();
  await timed('tới dòng cuối', () => page.keyboard.press('End'), cell('Khách 200000'));
  await button(page, 'Write SQL').click();
  const first = await timed(
    '100 dòng đầu khi đã nạp',
    () => button(page, 'Run').click(),
    cell('Khách 1'),
  );
  expect(first).toBeLessThan(3000);

  await openDataset(page, 'Rất lớn');
  await button(page, 'Stop').click();
  await expect(page.getByText('The query was stopped.')).toBeVisible();
  await button(page, 'Reload').click();
  await expect(cell('Khách 1')).toBeVisible({ timeout: 60_000 });
});

test('the command line does what the app does, and the CI command gives the same result', async ({
  openApp,
  workspace,
  bridge,
  server,
}) => {
  test.setTimeout(90_000);
  const outside = join(workspace.path, '..');
  await writeFile(
    join(outside, 'khach.csv'),
    'ma,ten,tp\n007,An,Huế\n008,Bình,Huế\n009,Chi,Đà Nẵng\n',
  );
  await writeFile(join(outside, 'no.json'), '{"data": [{"ma": "007", "no": 120}]}');
  await copyFile(SHEETS, join(outside, 'sales.xlsx'));
  const env = { HOME: join(bridge.folder, 'nha'), PATH: process.env.PATH ?? '' };
  const exec = promisify(execFile);
  const cli = async (...args: string[]) => {
    const { stdout } = await exec(commandLine, [...args, '--json'], { cwd: workspace.path, env });
    return JSON.parse(stdout);
  };

  await cli('dataset', 'create', '--name', 'Đơn');
  for (const name of ['khach.csv', 'no.json', 'sales.xlsx']) {
    await cli('dataset', 'source', 'add', 'Đơn', '--file', join('..', name));
  }
  const got = await cli('dataset', 'get', 'Đơn');
  expect(got.sources.map((one: { name: string; rows: number }) => [one.name, one.rows])).toEqual([
    ['khach', 3],
    ['no', 1],
    ['sales', 2],
  ]);
  const asked = await cli(
    'dataset',
    'query',
    'Đơn',
    '-q',
    'SELECT no FROM no WHERE ma = ?',
    '-p',
    '007',
  );
  expect(asked.rows).toEqual([[120]]);
  const join3 = 'SELECT k.ma, k.ten FROM khach k WHERE k.tp = ? ORDER BY k.ma';
  await cli('dataset', 'view', 'create', 'Đơn', 'theo nơi', '-q', join3);
  const ran = await cli('dataset', 'view', 'run', 'Đơn', 'theo nơi', '-p', 'Huế');
  expect(ran.rows).toEqual([
    ['007', 'An'],
    ['008', 'Bình'],
  ]);
  await expect(
    cli('dataset', 'query', 'Đơn', '-q', 'SELECT tuoi FROM khach'),
  ).rejects.toMatchObject({
    code: 1,
    stdout: expect.stringContaining('"ok":false'),
  });

  const shop = await workspace.add({ kind: 'collection', ...blankCollection('Kho') });
  await workspace.add(
    { kind: 'request', ...blankRequest({ name: 'Send', url: `${server.url}/echo?ma={{ma}}` }) },
    { parent: shop },
  );
  const sent = () => server.received.map((one) => one.path);
  await exec(
    commandLine,
    [
      'run',
      'collections/kho',
      '--iteration-data-dataset',
      'Đơn',
      '--iteration-data-view',
      'theo nơi',
      '--iteration-data-param',
      'Huế',
    ],
    { cwd: workspace.path, env },
  );
  expect(sent()).toEqual(['/echo?ma=007', '/echo?ma=008']);

  server.received.length = 0;
  await writeFile(
    join(outside, 'sau.js'),
    "const d = await pm.datasets('Đơn').executeView('theo nơi', ['Đà Nẵng']);\nconst [{ ten }] = await d.toArray();\npm.test(ten, () => pm.expect(ten).to.eql('Chi'));\n",
  );
  const script = join(outside, 'sau.js');
  const file = join(workspace.path, 'datasets/don.yaml');
  const printed = await exec(
    commandLine,
    ['send', `${server.url}/echo`, '--dataset', file, '--script-after', script],
    { cwd: outside, env },
  );
  expect(printed.stderr).toContain('✓ Chi');

  const page = await openApp();
  await page.getByRole('treeitem', { name: 'Kho' }).click();
  await page.keyboard.press('Meta+Shift+R');
  await page.getByRole('combobox', { name: 'Data for each iteration' }).click();
  await page.getByRole('option', { name: 'Dataset' }).click();
  await page.getByRole('combobox', { name: 'View used as data' }).click();
  await page.getByRole('option', { name: 'Đơn / theo nơi' }).click();
  await page.getByRole('textbox', { name: 'Parameter 1' }).fill('Huế');
  await expect(page.getByRole('region', { name: 'First rows of the view' })).toContainText('008');
  await button(page, 'Command for CI').click();
  const command = await dialog(page).locator('pre').textContent();
  await page.keyboard.press('Escape');
  server.received.length = 0;
  await button(page, 'Run 1 request').click();
  await expect.poll(() => sent().length).toBe(2);
  const fromApp = sent();
  server.received.length = 0;
  await exec('/bin/sh', ['-c', `s1post() { "${commandLine}" "$@"; }; ${command}`], {
    cwd: workspace.path,
    env,
  });
  expect(sent()).toEqual(fromApp);
});

test('deleting a dataset closes its YAML tab, keeping typed text until undone', async ({
  openApp,
  workspace,
}) => {
  await dataset(workspace, 'Kho hàng', 'kho.csv', 'ma,ten\n1,Sách\n');
  await dataset(workspace, 'Sổ nợ', 'no.csv', 'ma,tien\n1,10\n');
  const page = await openApp();
  const yaml = page.getByRole('textbox', { name: 'YAML content' }).filter({ visible: true });
  const remove = async (name: string) => {
    await page.getByRole('button', { name: `More actions for ${name}` }).click();
    await page.getByRole('menuitem', { name: 'Delete' }).click();
  };

  await openDataset(page, 'Sổ nợ');
  await button(page, 'Edit as YAML').click();
  await expect(yaml).toContainText('Sổ nợ');
  await remove('Sổ nợ');
  await expect(page.getByRole('tab', { name: /yaml/ })).toHaveCount(0);

  await openDataset(page, 'Kho hàng');
  await button(page, 'Edit as YAML').click();
  await yaml.click();
  await page.keyboard.press('ControlOrMeta+End');
  await page.keyboard.type('# ghi chú');
  await remove('Kho hàng');
  await expect(page.getByRole('tab', { name: /Deleted dataset/ })).toBeVisible();
  await expect(yaml).toContainText('# ghi chú');
  const undo = page.getByRole('dialog', { name: /Kho hàng/ });
  await undo.getByRole('button', { name: 'Undo' }).click();
  await expect(page.getByRole('tab', { name: /Kho hàng\.yaml/ })).toBeVisible();
  await button(page, 'Save').click();
  await expect(page.getByText('Saved', { exact: true })).toBeVisible();
});

test('rename a view from the left list, refusing a duplicate name', async ({
  openApp,
  workspace,
}) => {
  const id = await dataset(workspace, 'Kho hàng', 'kho.csv', 'ma,ten\n1,Sách\n', [
    ['Keep all', 'SELECT * FROM kho'],
  ]);
  const page = await openApp();
  await openDataset(page, 'Kho hàng');

  await part(page, 'Keep all').click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Rename…' }).click();
  await dialog(page).getByRole('textbox').fill('kho');
  await expect(dialog(page).getByRole('button', { name: 'Save' })).toBeDisabled();
  await dialog(page).getByRole('textbox').fill('toàn bộ kho');
  await dialog(page).getByRole('textbox').press('Enter');

  await expect(part(page, 'toàn bộ kho')).toBeVisible();
  expect((await read(workspace, id)).doc.views.map((view) => view.name)).toEqual(['toàn bộ kho']);
});

test('by keyboard alone you can write a query, save it as a view and copy from the table', async ({
  openApp,
  workspace,
}) => {
  await dataset(workspace, 'Kho', 'kho.csv', 'ma,ten\n1,Bút\n2,Thước\n');
  const page = await openApp();
  await page.evaluate(() => {
    const texts: string[] = [];
    Object.assign(window, { copied: texts });
    navigator.clipboard.writeText = async (text) => void texts.push(text);
  });
  const copied = () => page.evaluate(() => (window as unknown as { copied: string[] }).copied);
  await openDataset(page, 'Kho');
  await button(page, 'New SQL query').press('Enter');
  await sql(page).pressSequentially('SELECT ma, ten FROM kho WHERE ma > 1');
  await page.keyboard.press('ControlOrMeta+Enter');
  await expect(grid(page).getByRole('gridcell')).toHaveText(['2', 'Thước']);

  await page.keyboard.press('ControlOrMeta+s');
  await expect(dialog(page).getByRole('textbox')).toBeFocused();
  await page.keyboard.type('từ hai');
  await page.keyboard.press('Enter');
  await expect(part(page, 'từ hai')).toBeVisible();

  await grid(page).focus();
  await page.keyboard.press('ArrowRight');
  await page.keyboard.press('ControlOrMeta+c');
  await page.keyboard.press('ControlOrMeta+Shift+c');
  await page.keyboard.press('ControlOrMeta+Alt+c');
  await expect.poll(copied).toEqual(['Thước', '2\tThước', '{"ma":2,"ten":"Thước"}']);
  await page.keyboard.press('Shift+F10');
  await expect(page.getByRole('menuitem', { name: 'Copy cell' })).toBeVisible();
});
