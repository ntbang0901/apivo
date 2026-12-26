import { blankConfig } from '../../src/features/runner/config';
import { blankCollection, blankRequest } from '../../src/state/blank';
import { expect, test } from './app';

test('hai lần chạy ở hai tab, đổi tab liên tục thì khung kết quả không bao giờ trắng', async ({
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
  // Kết quả đọc chậm, nên khung của nó dựng ra lúc người dùng đã sang tab khác.
  await page.route('**/rpc', async (route) => {
    if (route.request().postData()?.includes('"run.rows"')) {
      await new Promise((done) => setTimeout(done, 700));
    }
    await route.continue();
  });
  // Trang bận 80% thời gian, như máy đang tải nặng.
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
    await page.getByRole('menuitem', { name: 'Chạy…' }).click();
    await page.getByRole('tab', { name: new RegExp(`Chạy ${name}`) }).dblclick();
    await page.getByRole('button', { name: 'Chạy 30 request' }).filter({ visible: true }).click();
    // Rời đi trước khi kết quả kịp đọc xong.
    await page.getByRole('treeitem', { name: 'Một', exact: true }).dblclick();
    await page.waitForTimeout(1500);
  }

  const blank: string[] = [];
  const look = async (when: string) => {
    for (const [role, name] of [
      ['listbox', 'Kết quả từng request'],
      ['region', 'Tổng kết'],
    ] as const) {
      const shown = page.getByRole(role, { name }).filter({ visible: true });
      const box = (await shown.count()) === 1 ? await shown.boundingBox() : null;
      if (!box || box.height < 60 || box.width < 200) {
        blank.push(`${when}: ${name} ${JSON.stringify(box)}`);
      }
    }
  };
  for (let turn = 0; turn < 40; turn += 1) {
    const name = turn % 2 ? 'Một' : 'Hai';
    await page.getByRole('tab', { name: new RegExp(`Chạy ${name}`) }).click();
    if (turn % 7 === 0) await page.setViewportSize({ width: turn % 14 ? 1280 : 900, height: 720 });
    await page.waitForTimeout(turn % 3 === 0 ? 120 : 10);
    await look(`lượt ${turn}`);
  }
  expect(blank).toEqual([]);
  expect(errors).toEqual([]);
});
