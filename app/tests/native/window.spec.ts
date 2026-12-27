import { readFile } from 'node:fs/promises';
import { join } from 'node:path';
import { expect, test } from './app';

test('cửa sổ thật nối được với phần ruột, và tắt mà không mất chữ', async ({ data }) => {
  test.setTimeout(120_000);
  const report = await data.run<{
    editorDisplay: string;
    hacked: boolean;
    forbidden: string[];
    webMenu: string;
  }>('window.js');
  expect(report.forbidden).toEqual([]);
  expect(report.hacked).toBe(false);
  expect(report.editorDisplay).toBe('flex');
  expect(report.webMenu).toBe('bị chặn');
  expect(report.menu.map(({ title }) => title)).toEqual([
    's1post',
    'Tệp',
    'Sửa',
    'Request',
    'Xem',
    'Cửa sổ',
    'Trợ giúp',
  ]);
  expect(report.menu[0]?.items).toContain('Thoát s1post');
  expect(report.menu[1]?.items).toContain('Request mới');

  const bridge = await data.openBridge();
  await bridge.call('workspace.open', { path: data.shop.path });
  const drafts = await bridge.call('draft.list', {}, data.shop.id);
  expect(JSON.stringify(drafts)).toContain('https://a.test/vua-go-xong');
  await bridge.stop();
});

test('tải lại cửa sổ thì chữ vừa gõ còn nguyên, và nhật ký biết app đã tắt đàng hoàng', async ({
  data,
}) => {
  test.setTimeout(120_000);
  const { steps } = await data.run('reload.js');
  expect(steps).toEqual(['chữ vẫn còn sau khi tải lại']);
  const log = await readFile(join(data.folder, 'data/logs/s1post.log'), 'utf8');
  expect(log.trimEnd().split('\n').at(-1)).toMatch(/ {2}app closed$/);
});

test('trang bị treo thì bấm đóng cửa sổ vẫn đóng được', async ({ data }) => {
  test.setTimeout(120_000);
  await data.run('stuck.js');
  const log = await readFile(join(data.folder, 'data/logs/s1post.log'), 'utf8');
  expect(log).toContain('window main did not close on its own and was closed by force');
});

test('mỗi workspace một cửa sổ, link và thư mục tới đúng cửa sổ của nó', async ({ data }) => {
  test.setTimeout(120_000);
  const link = new URLSearchParams({
    workspace: data.shop.id,
    item: data.items['Thêm sách'] ?? '',
  });
  const report = await data.run<{ afterLink: string; visible: number }>('windows.js', {
    link: `s1post://open?${link}`,
  });
  expect(report.afterLink).toBe('[Cửa hàng sách] Kho hàng');
  expect(report.visible).toBe(0);
});

test('mở app cùng một thư mục thì vào thẳng workspace đó', async ({ data }) => {
  test.setTimeout(120_000);
  const report = await data.run('launch.js', {}, { args: ['kho hàng'] });
  expect(report.titles).toBe('[Kho hàng]');
});

test('macOS đưa được thư mục và link tới app', async ({ data }) => {
  test.skip(process.platform !== 'darwin');
  test.setTimeout(120_000);
  const folder = await data.run('launch.js', {}, { opened: [data.depot.path] });
  expect(folder.titles).toBe('[Kho hàng]');

  const link = new URLSearchParams({ workspace: data.depot.id, item: data.receipts });
  const linked = await data.run('launch.js', {}, { opened: [`s1post://open?${link}`] });
  expect(linked.titles).toBe('[Kho hàng]');
  expect(linked.tab).toBe('Phiếu nhập');
});
