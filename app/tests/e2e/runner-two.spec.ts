import { blankConfig } from '../../src/features/runner/config';
import { blankCollection, blankRequest } from '../../src/state/blank';
import { expect, test } from './app';

test('chuyển tab đã cuộn sang khung khác thì danh sách kết quả vẫn đủ dòng và giữ chỗ đang xem', async ({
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
  await page.getByRole('menuitem', { name: 'Chạy…' }).click();
  const tab = page.getByRole('tab', { name: /Chạy Một/ });
  await tab.dblclick();
  await page.getByRole('button', { name: 'Chạy 80 request' }).click();
  await expect(page.getByText('80/80 request')).toBeVisible();
  const list = page.getByRole('listbox', { name: 'Kết quả từng request' });
  /** Vị trí cuộn và số dòng đang thật sự nằm trong khung nhìn. */
  const seen = () =>
    list.evaluate((box) => {
      const { top, bottom } = box.getBoundingClientRect();
      const rows = [...box.querySelectorAll('[role=option]')].filter((row) => {
        const place = row.getBoundingClientRect();
        return place.bottom > top && place.top < bottom;
      });
      return { at: box.scrollTop, rows: rows.length };
    });
  // Khung vừa hiện còn đang xếp chỗ, máy bận thì một lần đặt chỗ cuộn chưa tới được đáy.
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

  // Hai khung bằng nhau, mỗi khung còn một tab để không khung nào biến mất khi chuyển.
  await page.getByRole('treeitem', { name: 'Hai', exact: true }).dblclick();
  await tab.click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Tách sang phải' }).click();
  await page.getByRole('treeitem', { name: 'Ba', exact: true }).dblclick();
  await tab.click();
  await scrollDown();

  // Đang hiện: kéo sang khung kia.
  await tab.dragTo(page.getByRole('tab', { name: 'Hai' }));
  await stillThere();

  // Đang ẩn sau tab khác lúc khung bị xếp lại.
  await page.getByRole('tab', { name: 'Hai' }).click();
  await tab.click();
  await stillThere();
});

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
      } else if (role === 'listbox' && !(await shown.getByRole('option').count())) {
        blank.push(`${when}: ${name} không có dòng nào`);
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
