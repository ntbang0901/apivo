import { blankConfig } from '../../src/features/runner/config';
import { blankCollection, blankRequest } from '../../src/state/blank';
import { expect, test } from './app';

test('moving a scrolled tab to the other pane keeps the result list complete and its position', async ({
  openApp,
  workspace,
  server,
}) => {
  const run = await workspace.add({ kind: 'collection', ...blankCollection('Một') });
  for (let at = 0; at < 80; at += 1) {
    const request = blankRequest({ name: `R${at}`, url: `${server.url}/books` });
    await workspace.add({ kind: 'request', ...request }, { parent: run });
  }
  await workspace.add({ kind: 'collection', ...blankCollection('Hai') });
  await workspace.add({ kind: 'collection', ...blankCollection('Ba') });
  const page = await openApp();
  await page.getByRole('treeitem', { name: 'Một', exact: true }).click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Run…' }).click();
  const tab = page.getByRole('tab', { name: /Run Một/ });
  await tab.dblclick();
  await page.getByRole('button', { name: 'Run 80 requests' }).click();
  await expect(page.getByText('80/80 request')).toBeVisible();
  const list = page.getByRole('listbox', { name: 'Results by request' });
  /** The scroll position and the number of rows really in view. */
  const seen = () =>
    list.evaluate((box) => {
      const { top, bottom } = box.getBoundingClientRect();
      const rows = [...box.querySelectorAll('[role=option]')].filter((row) => {
        const place = row.getBoundingClientRect();
        return place.bottom > top && place.top < bottom;
      });
      return { at: box.scrollTop, rows: rows.length };
    });
  // A just shown pane is still laying out; on a busy machine one scroll set does not reach the bottom.
  const scrollDown = () =>
    expect(async () => {
      await list.evaluate((box) => {
        box.scrollTop = box.scrollHeight;
      });
      await expect(list.getByRole('option', { name: /R79/ })).toBeInViewport({ timeout: 1000 });
    }).toPass();
  const full = { at: expect.any(Number), rows: expect.any(Number) };
  const stillThere = async () => {
    await expect.poll(async () => (await seen()).rows).toBeGreaterThan(5);
    await expect.poll(async () => (await seen()).at).toBeGreaterThan(500);
    expect(await seen()).toEqual(full);
  };

  // Two equal panes, each keeping one tab so neither vanishes on moving.
  await page.getByRole('treeitem', { name: 'Hai', exact: true }).dblclick();
  await tab.click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Split right' }).click();
  await page.getByRole('treeitem', { name: 'Ba', exact: true }).dblclick();
  await tab.click();
  await scrollDown();

  // Showing: drag to the other pane.
  await tab.dragTo(page.getByRole('tab', { name: 'Hai' }));
  await stillThere();

  // Hidden behind another tab when the panes are rearranged.
  await page.getByRole('tab', { name: 'Hai' }).click();
  await tab.click();
  await stillThere();
});

test('two runs in two tabs, switching constantly, never show a blank results pane', async ({
  openApp,
  workspace,
  server,
}) => {
  test.setTimeout(90_000);
  for (const name of ['Một', 'Hai']) {
    const id = await workspace.add({ kind: 'collection', ...blankCollection(name) });
    for (let at = 0; at < 30; at += 1) {
      const request = blankRequest({ name: `R${at}`, url: `${server.url}/slow?ms=15` });
      await workspace.add({ kind: 'request', ...request }, { parent: id });
    }
    await workspace.call('state.set', {
      key: `run ${id}`,
      value: {
        targets: [id],
        config: blankConfig({ iterations: 20, threads: 3 }),
        shown: null,
        view: 'setup',
      },
      app: false,
    });
  }
  const page = await openApp();
  // The result reads slowly, so its pane builds after the user moved to another tab.
  await page.route('**/rpc', async (route) => {
    if (route.request().postData()?.includes('"run.rows"')) {
      await new Promise((done) => setTimeout(done, 700));
    }
    await route.continue();
  });
  // The page is busy 80% of the time, like a heavily loaded machine.
  await page.evaluate(() => {
    setInterval(() => {
      const start = performance.now();
      while (performance.now() - start < 40);
    }, 50);
  });
  const errors: string[] = [];
  page.on('pageerror', (error) => errors.push(error.message));
  page.on('console', (message) => message.type() === 'error' && errors.push(message.text()));
  for (const name of ['Một', 'Hai']) {
    await page.getByRole('treeitem', { name, exact: true }).click({ button: 'right' });
    await page.getByRole('menuitem', { name: 'Run…' }).click();
    await page.getByRole('tab', { name: new RegExp(`Run ${name}`) }).dblclick();
    await page.getByRole('button', { name: 'Run 30 requests' }).filter({ visible: true }).click();
    // Leaves before the result finishes reading.
    await page.getByRole('treeitem', { name: 'Một', exact: true }).dblclick();
    await page.waitForTimeout(1500);
  }

  const blank: string[] = [];
  const look = async (when: string) => {
    for (const [role, name] of [
      ['listbox', 'Results by request'],
      ['region', 'Summary'],
    ] as const) {
      const shown = page.getByRole(role, { name }).filter({ visible: true });
      const box = (await shown.count()) === 1 ? await shown.boundingBox() : null;
      if (!box || box.height < 60 || box.width < 200) {
        blank.push(`${when}: ${name} ${JSON.stringify(box)}`);
      } else if (role === 'listbox' && !(await shown.getByRole('option').count())) {
        blank.push(`${when}: ${name} không có dòng nào`);
      }
    }
  };
  for (let turn = 0; turn < 40; turn += 1) {
    const name = turn % 2 ? 'Một' : 'Hai';
    await page.getByRole('tab', { name: new RegExp(`Run ${name}`) }).click();
    if (turn % 7 === 0) await page.setViewportSize({ width: turn % 14 ? 1280 : 900, height: 720 });
    await page.waitForTimeout(turn % 3 === 0 ? 120 : 10);
    await look(`lượt ${turn}`);
  }
  expect(blank).toEqual([]);
  expect(errors).toEqual([]);
});
