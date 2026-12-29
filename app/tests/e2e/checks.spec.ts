import { execFile } from 'node:child_process';
import { join } from 'node:path';
import type { Locator, Page } from '@playwright/test';
import { blankCollection, blankFolder, blankRequest } from '../../src/state/blank';
import { expect, test } from './app';
import { commandLine } from './bridge';

const price = (value: number) => JSON.stringify({ ten: 'Số đỏ', gia: value });

const tab = (page: Page, list: string, name: RegExp) =>
  page.getByRole('tablist', { name: list }).getByRole('tab', { name });
const tree = (page: Page, name: RegExp) => page.getByRole('treeitem', { name });
const results = (page: Page) => page.getByRole('list').filter({ visible: true }).last();

async function send(page: Page, times: number, received: () => number) {
  await page.getByRole('button', { name: 'Send', exact: true }).click();
  await expect.poll(received).toBe(times);
}

/** Right-clicks the text of the response body. */
const rightClickBody = (page: Page, text: string | RegExp): Promise<void> =>
  page.locator('.cm-content').filter({ visible: true }).last().getByText(text).click({
    button: 'right',
  });

test('check a value from the response, see it pass then fail, and check on a folder', async ({
  openApp,
  server,
  workspace,
}) => {
  server.files.set('/gia', price(45000));
  const collection = await workspace.add({ kind: 'collection', ...blankCollection('Kho') });
  const folder = await workspace.add(
    { kind: 'folder', ...blankFolder('Sách') },
    { parent: collection },
  );
  await workspace.add(
    { kind: 'request', ...blankRequest({ name: 'Xem giá', url: `${server.url}/gia` }) },
    { parent: folder },
  );
  const page = await openApp();
  await tree(page, /Kho/).click();
  await page.keyboard.press('ArrowRight');
  await tree(page, /Sách/).click();
  await page.keyboard.press('ArrowRight');

  // A check placed on a folder.
  await tree(page, /Sách/).dblclick();
  await tab(page, 'Folder sections', /Checks/).click();
  await page.getByRole('button', { name: 'Status code 200' }).click();
  await page.keyboard.press('Meta+s');
  await expect
    .poll(async () => (await workspace.call('item.lineage', { id: folder }))[0]?.checks.length)
    .toBe(1);

  await tree(page, /Xem giá/).dblclick();
  const received = () => server.received.length;
  await send(page, 1, received);
  await rightClickBody(page, '45000');
  await page.getByRole('menuitem', { name: 'Check this value' }).click();
  await expect(page.getByText('Added 1 row to the Checks table')).toBeVisible();

  await tab(page, 'Request sections', /Checks/).click();
  await expect(page.getByRole('combobox', { name: 'Where to look in row 1' })).toHaveValue('$.gia');
  await expect(page.getByRole('combobox', { name: 'Expected value in row 1' })).toHaveValue(
    '45000',
  );
  await expect(page.getByText('1 more check from “Sách”')).toBeVisible();

  await send(page, 2, received);
  await expect(page.getByRole('img', { name: 'Passed' })).toBeVisible();
  await expect(tab(page, 'Response sections', /Test results/)).toContainText('2/2');

  server.files.set('/gia', price(50000));
  await send(page, 3, received);
  await expect(page.getByRole('img', { name: 'Failed' })).toBeVisible();
  await expect(page.getByText('Last send: got 50000')).toBeVisible();
  await tab(page, 'Response sections', /Test results/).click();
  await expect(results(page)).toContainText('$.gia equals 45000');
  await expect(results(page)).toContainText('got 50000');
  await expect(page.getByRole('button', { name: 'Sách, Checks table' })).toBeVisible();

  // Converted to a script it still passes.
  server.files.set('/gia', price(45000));
  await page.getByRole('button', { name: 'Turn into a script…' }).click();
  const dialog = page.getByRole('dialog', { name: 'Turn into a script' });
  await expect(dialog.getByRole('checkbox', { name: '$.gia equals 45000' })).toBeChecked();
  await dialog.getByRole('button', { name: 'Turn into a script' }).click();
  const script = page.locator('.cm-content').filter({ visible: true }).first();
  await expect(script).toContainText('equals(json("$.gia"');
  await send(page, 4, received);
  await tab(page, 'Response sections', /Test results/).click();
  await expect(tab(page, 'Response sections', /Test results/)).toContainText('2/2');
});

test('build a check set from the response, edit by keyboard and save to file', async ({
  openApp,
  server,
  workspace,
}) => {
  const collection = await workspace.add({ kind: 'collection', ...blankCollection('Kho') });
  const id = await workspace.add(
    { kind: 'request', ...blankRequest({ name: 'Sách', url: `${server.url}/books` }) },
    { parent: collection },
  );
  const page = await openApp();
  await tree(page, /Kho/).click();
  await page.keyboard.press('ArrowRight');
  await tree(page, /Sách/).dblclick();
  await send(page, 1, () => server.received.length);
  await page.getByRole('button', { name: 'More actions for the response' }).click();
  await page.getByRole('menuitem', { name: 'Create checks from the response' }).click();
  const rows = page.getByRole('list', { name: 'Checks' }).getByRole('listitem');
  await expect(rows).toHaveCount(5);
  await page.getByRole('button', { name: 'Delete row 2' }).click();
  await expect(rows).toHaveCount(4);

  await page.getByRole('button', { name: 'Add a check', exact: true }).click();
  const value: Locator = page.getByRole('combobox', { name: 'Expected value in row 5' });
  await expect(value).toBeFocused();
  await page.keyboard.press('Meta+a');
  await page.keyboard.type('201');
  await page.keyboard.press('Meta+Enter');
  await expect.poll(() => server.received.length).toBe(2);
  await expect(page.getByText('Last send: got 200')).toBeVisible();

  await page.keyboard.press('Meta+s');
  await expect
    .poll(async () => {
      const { doc } = await workspace.call('item.read', { id });
      return doc.kind === 'request' ? doc.checks.map((row) => `${row.check} ${row.value}`) : [];
    })
    .toEqual(['status 200', 'header application/json', 'json integer', 'json array', 'status 201']);
});

test('a masked-name row still shows its result, and with a failed script the table says why it did not run', async ({
  openApp,
  server,
  workspace,
}) => {
  server.files.set('/gia', price(45000));
  const collection = await workspace.add({ kind: 'collection', ...blankCollection('Kho') });
  // Text looking like a password is in the test name, so the name is masked in results.
  const secret = 'password=hunter2-rat-kin';
  const row = {
    check: 'body',
    path: '',
    is: 'notContains',
    value: secret,
    name: '',
    enabled: true,
  };
  await workspace.add(
    {
      kind: 'request',
      ...blankRequest({ name: 'Xem giá', url: `${server.url}/gia` }),
      checks: [row],
    },
    { parent: collection },
  );
  const page = await openApp();
  await tree(page, /Kho/).click();
  await page.keyboard.press('ArrowRight');
  await tree(page, /Xem giá/).dblclick();
  const received = () => server.received.length;
  await send(page, 1, received);
  await tab(page, 'Request sections', /Checks/).click();
  await expect(page.getByRole('img', { name: 'Passed' })).toBeVisible();

  await tab(page, 'Request sections', /Scripts/).click();
  await tab(page, 'When to run', /Post-response/).click();
  await page.locator('.cm-content').filter({ visible: true }).first().click();
  await page.keyboard.insertText("throw new Error('hỏng rồi');");
  await send(page, 2, received);
  await tab(page, 'Request sections', /Checks/).click();
  await expect(
    page.getByText('The last send never reached this row because the After response script failed'),
  ).toBeVisible();
  await expect(page.getByRole('img', { name: 'Passed' })).toHaveCount(0);
});

test('the command line and collection runs use the same check table, and run results can be visualized', async ({
  openApp,
  server,
  workspace,
  bridge,
}) => {
  server.files.set('/gia', price(45000));
  const collection = await workspace.add({ kind: 'collection', ...blankCollection('Kho') });
  const row = { check: 'json', path: '$.gia', is: 'equals', value: '1', name: '', enabled: true };
  await workspace.add(
    {
      kind: 'request',
      ...blankRequest({ name: 'Xem giá', url: `${server.url}/gia` }),
      checks: [row],
      scripts: {
        beforeRequest: '',
        afterResponse: "pm.visualizer.set('<h1>{{ten}}</h1>', pm.response.json());",
      },
    },
    { parent: collection },
  );

  // The fake server runs in the test process, so the command line must not be awaited blocking.
  const printed = await new Promise<{ code: unknown; stdout: string }>((done) => {
    execFile(
      commandLine,
      ['run', workspace.path],
      { env: { ...process.env, HOME: join(bridge.folder, 'nha') } },
      (error, stdout) => done({ code: error?.code ?? 0, stdout }),
    );
  });
  expect(printed.stdout).toContain('$.gia equals 1');
  expect(printed.stdout).toContain('got 45000');
  expect(printed.code).toBe(1);

  const page = await openApp();
  await tree(page, /Kho/).click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Run…' }).click();
  await page.getByRole('button', { name: 'Run 1 request' }).filter({ visible: true }).click();
  await page.getByRole('option', { name: /Xem giá/ }).click();
  const detail = page.getByRole('region', { name: 'Details of the selected row' });
  await detail.getByRole('tab', { name: /Test results/ }).click();
  await expect(detail).toContainText('$.gia equals 1');
  await expect(detail).toContainText('got 45000');
  await detail.getByRole('tab', { name: /Visualize/ }).click();
  await expect(
    detail.locator('iframe[title="Visualizer page"]').contentFrame().getByRole('heading'),
  ).toHaveText('Số đỏ');
});

test('a linked request says whose Checks table it takes before editing', async ({
  openApp,
  server,
  workspace,
}) => {
  const collection = await workspace.add({ kind: 'collection', ...blankCollection('Kho') });
  const row = { check: 'status', path: '', is: 'equals', value: '200', name: '', enabled: true };
  const source = blankRequest({ name: 'Bản gốc', url: `${server.url}/books` });
  const origin = await workspace.add(
    { kind: 'request', ...source, checks: [row] },
    { parent: collection },
  );
  await workspace.add(
    { kind: 'request', ...source, checks: [row], name: 'Bản theo', link: { to: origin, own: [] } },
    { parent: collection },
  );
  const page = await openApp();
  await tree(page, /Kho/).click();
  await page.keyboard.press('ArrowRight');
  await tree(page, /Bản theo/).dblclick();
  await tab(page, 'Request sections', /Checks/).click();
  const rows = page.getByRole('list', { name: 'Checks' }).getByRole('listitem');
  await expect(rows).toHaveCount(1);
  await expect(page.getByRole('button', { name: 'Only here' })).toBeVisible();

  await page.getByRole('button', { name: 'Under 500 ms' }).click();
  await expect(rows).toHaveCount(2);
  await expect(page.getByText('Scripts and Checks: from “Bản gốc”. Edit where?')).toBeVisible();
  await page.getByRole('button', { name: 'Only here' }).click();
  await expect(page.getByText('Written here, not following “Bản gốc”')).toBeVisible();
  await page.getByRole('button', { name: 'Use the original' }).click();
  await expect(rows).toHaveCount(1);
});
