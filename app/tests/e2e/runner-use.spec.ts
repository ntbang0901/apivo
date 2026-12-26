import { readFile } from 'node:fs/promises';
import { join } from 'node:path';
import type { Locator, Page } from '@playwright/test';
import { blankConfig } from '../../src/features/runner/config';
import { blankCollection, blankEnvironment, blankRequest } from '../../src/state/blank';
import { expect, type TestWorkspace, test } from './app';

/** Những cách dùng phần chạy collection mà đi thẳng một mạch thì không gặp. */

const button = (page: Page, name: string | RegExp) =>
  page.getByRole('button', { name, exact: typeof name === 'string' }).filter({ visible: true });
const again = (page: Page) => button(page, 'Chạy lại');
const results = (page: Page) => page.getByRole('listbox', { name: 'Kết quả từng request' });
const summary = (page: Page) => page.getByRole('region', { name: 'Tổng kết' });

const shop = ({ add }: TestWorkspace) => add({ kind: 'collection', ...blankCollection('Kho') });
const put = ({ add }: TestWorkspace, parent: string, name: string, url: string, test = '') =>
  add(
    {
      kind: 'request',
      ...blankRequest({ name, url, scripts: { beforeRequest: '', afterResponse: test } }),
    },
    { parent },
  );

/** Chọn collection trong cây rồi mở phần chạy bằng phím. */
async function openSetup(page: Page): Promise<void> {
  await page.getByRole('treeitem', { name: 'Kho' }).click();
  await page.keyboard.press('Meta+Shift+R');
  await expect(page.getByRole('region', { name: 'Request sẽ chạy' })).toBeVisible();
}

async function openList(page: Page): Promise<void> {
  await page.keyboard.press('Meta+k');
  await page.keyboard.type('xem các lần chạy');
  await page.getByRole('option', { name: /Xem các lần chạy collection/ }).click();
}

test('bấm đúp nút chạy thì vẫn chỉ chạy một lần', async ({ openApp, workspace, server }) => {
  const id = await shop(workspace);
  await put(workspace, id, 'A', `${server.url}/books`);
  const page = await openApp();
  const count = async () => (await workspace.call('run.list')).length;
  await openSetup(page);
  await button(page, 'Chạy 1 request').dblclick();
  await expect(again(page)).toBeVisible();
  await page.waitForTimeout(500);
  expect(await count()).toBe(1);
  await again(page).dblclick();
  await expect.poll(count).toBe(2);
  await page.waitForTimeout(500);
  expect(await count()).toBe(2);
});

test('chạy, tới chỗ hỏng, chạy lại đúng dòng đó mà không cần chuột', async ({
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
  await expect(page.getByRole('listbox', { name: 'Request sẽ chạy' })).toBeFocused();
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('Space');
  await page.keyboard.press('Meta+Shift+R');
  await expect(again(page)).toBeVisible();
  await expect(results(page)).toBeFocused();

  await page.getByRole('searchbox', { name: 'Tìm theo tên request' }).click();
  await page.keyboard.press('F8');
  await expect(results(page)).toBeFocused();
  const detail = page.getByRole('region', { name: 'Chi tiết dòng đang chọn' });
  await expect(detail).toContainText('B');
  await page.keyboard.press('r');
  await expect(page.getByText('1/1 request')).toBeVisible();
  await expect(results(page)).toBeFocused();
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('Enter');
  await expect(page.getByRole('tab', { name: 'B', selected: true })).toBeVisible();
});

test('mở phần chạy từ menu thì con trỏ bàn phím vào danh sách request', async ({
  openApp,
  workspace,
  server,
}) => {
  const id = await shop(workspace);
  await put(workspace, id, 'A', `${server.url}/books`);
  const page = await openApp();
  await page.getByRole('treeitem', { name: 'Kho' }).click();
  await page.keyboard.press('Shift+F10');
  await page.getByRole('menuitem', { name: 'Chạy…' }).press('Enter');
  await expect(page.getByRole('listbox', { name: 'Request sẽ chạy' })).toBeFocused();
});

test('chạy lại dùng môi trường của lần đó, dù app đã sang môi trường khác', async ({
  openApp,
  workspace,
  server,
}) => {
  const id = await shop(workspace);
  await put(workspace, id, 'A', `${server.url}/{{noi}}`);
  for (const [name, value] of [
    ['Thử', 'thu'],
    ['Thật', 'that'],
  ] as const) {
    const scope = await workspace.add({ kind: 'environment', ...blankEnvironment(name) });
    await workspace.call('variables.set', { scope, name: 'noi', value, secret: false });
  }
  const page = await openApp();
  const use = async (name: string) => {
    await page.getByRole('button', { name: /^Môi trường: / }).click();
    const picker = page.getByRole('dialog', { name: 'Chọn môi trường' });
    await picker.getByRole('button', { name, exact: true }).click();
    await expect(button(page, `Môi trường: ${name}`)).toBeVisible();
  };
  await use('Thử');
  await openSetup(page);
  await button(page, 'Chạy 1 request').click();
  await expect(again(page)).toBeVisible();
  await use('Thật');
  await again(page).click();
  const paths = () => server.received.map(({ path }) => path);
  await expect.poll(paths).toEqual(['/thu', '/thu']);

  // Muốn sang môi trường mới thì chạy từ phần cấu hình, và phần so sánh nói rõ là khác chỗ.
  await expect(again(page)).toBeVisible();
  await page.getByRole('radio', { name: 'Cấu hình' }).click();
  await button(page, 'Chạy 1 request').click();
  await expect.poll(paths).toEqual(['/thu', '/thu', '/that']);
  await expect(summary(page)).toContainText('ở môi trường Thử');
});

test('lần đang chạy thì không mời xóa, dừng rồi mới xóa được', async ({
  openApp,
  workspace,
  server,
}) => {
  const id = await shop(workspace);
  await put(workspace, id, 'Đợi', `${server.url}/slow?ms=30000`);
  const page = await openApp();
  await workspace.call('run.start', { targets: [id], config: blankConfig() });
  await openList(page);
  const run = page.getByRole('listbox', { name: 'Các lần chạy' }).getByRole('option');
  await run.click({ button: 'right' });
  await expect(page.getByRole('menuitem', { name: 'Xem kết quả' })).toBeVisible();
  await expect(page.getByRole('menuitem', { name: /Xóa/ })).toHaveCount(0);
  await page.keyboard.press('Escape');
  await page.getByRole('listbox', { name: 'Các lần chạy' }).press('Delete');
  await expect(page.getByText('Lần chạy này chưa xong, hãy dừng nó rồi mới xóa')).toBeVisible();

  await run.click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Dừng' }).click();
  await expect(run).toHaveAccessibleName(/Đã dừng/);
  await run.click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Xóa 1 lần chạy' }).click();
  await expect(run).toHaveCount(0);
});

/** Thả một file vào giữa cửa sổ, như khi kéo nó từ ngoài vào. */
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

test('kéo file kết quả vào phần chạy thì mở ra xem, file khác thì vào hộp nhập', async ({
  openApp,
  workspace,
  server,
}) => {
  const id = await shop(workspace);
  await put(workspace, id, 'A', `${server.url}/books`);
  const page = await openApp();
  await openSetup(page);
  await button(page, 'Chạy 1 request').click();
  await expect(again(page)).toBeVisible();
  const [run] = await workspace.call('run.list');
  const path = join(workspace.path, 'ket-qua.json');
  await workspace.call('run.export', { run: run?.id ?? 0, format: 'json', path });

  await drop(page, 'ket-qua.json', await readFile(path, 'utf8'));
  await expect.poll(async () => (await workspace.call('run.list')).length).toBe(2);
  await expect(page.getByRole('tab', { name: 'Chạy Kho' })).toHaveCount(2);
  await expect(results(page).getByRole('option', { name: 'Đạt, A, 200' })).toBeVisible();

  const schema = 'https://schema.getpostman.com/json/collection/v2.1.0/collection.json';
  await drop(page, 'cu.json', JSON.stringify({ info: { name: 'Cũ', schema }, item: [] }));
  await expect(page.getByRole('dialog')).toContainText('Cũ');
});

test('số gõ quá tay được giữ trong khoảng chạy được', async ({ openApp, workspace, server }) => {
  const id = await shop(workspace);
  await put(workspace, id, 'A', `${server.url}/books`);
  const page = await openApp();
  await openSetup(page);
  for (const name of ['Nghỉ giữa hai request', 'Cách nhau']) {
    await page.getByLabel(name).fill('99999999999');
    await expect(page.getByLabel(name)).toHaveValue('3600000');
  }
  await button(page, 'Chạy 1 request').click();
  await expect(again(page)).toBeVisible();
});

test('tên rất dài không đẩy số liệu ra ngoài', async ({ openApp, workspace, server }) => {
  const id = await workspace.add({ kind: 'collection', ...blankCollection('Kho dài '.repeat(30)) });
  await put(workspace, id, 'Tên rất dài '.repeat(20), `${server.url}/books`);
  const page = await openApp();
  await openSetup(page);
  await button(page, 'Chạy 1 request').click();
  await expect(again(page)).toBeVisible();
  const wide = await summary(page).evaluate((box) => box.scrollWidth - box.clientWidth);
  expect(wide).toBe(0);
  const icon = page.getByRole('tab', { name: /^(Không có gì để chấm|Đạt hết)?\s*Chạy Kho/ });
  expect((await icon.locator('svg').first().boundingBox())?.width).toBe(14);
});

test('F8 cuộn dòng hỏng vào hẳn trong khung, cửa sổ hẹp vẫn đủ nút', async ({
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
  await button(page, 'Chạy 30 request').click();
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
  const detail = page.getByRole('region', { name: 'Chi tiết dòng đang chọn' });
  expect(await detail.evaluate((box) => box.scrollWidth - box.clientWidth)).toBe(0);
});

test('bấm Dừng, đóng chi tiết hay xóa thì con trỏ bàn phím vẫn ở danh sách', async ({
  openApp,
  workspace,
  server,
}) => {
  const id = await shop(workspace);
  await put(workspace, id, 'Nhanh', `${server.url}/books`);
  await put(workspace, id, 'Đợi', `${server.url}/slow?ms=30000`);
  const page = await openApp();
  await openSetup(page);
  await button(page, 'Chạy 2 request').click();
  await expect(results(page)).toBeVisible();
  await button(page, 'Dừng').click();
  await expect(again(page)).toBeVisible();
  await expect(results(page)).toBeFocused();
  await page.keyboard.press('ArrowDown');
  await button(page, 'Về trang tổng kết').click();
  await expect(results(page)).toBeFocused();

  await openList(page);
  const list = page.getByRole('listbox', { name: 'Các lần chạy' });
  await workspace.call('run.start', { targets: [id], config: blankConfig() });
  await expect(list.getByRole('option')).toHaveCount(2);
  await expect(list).toBeFocused();
  await page.keyboard.press('End');
  await page.keyboard.press('Space');
  await button(page, 'Xóa').click();
  await expect(list.getByRole('option')).toHaveCount(1);
  await expect(list).toBeFocused();
});

test('mốc dưới biểu đồ thời gian nằm ở cuối khoảng của nó', async ({
  openApp,
  workspace,
  server,
}) => {
  const id = await shop(workspace);
  await put(workspace, id, 'Nhanh', `${server.url}/books`);
  const page = await openApp();
  await openSetup(page);
  await button(page, 'Chạy 1 request').click();
  const column = page
    .getByRole('list', { name: 'Phân bố thời gian trả lời' })
    .locator('li')
    .first();
  const [bar, mark] = await Promise.all([
    column.boundingBox(),
    column.getByText('50 ms').boundingBox(),
  ]);
  const end = (box: typeof bar) => (box ? box.x + box.width : 0);
  expect(Math.abs(end(bar) - end(mark))).toBeLessThan(1);
});
