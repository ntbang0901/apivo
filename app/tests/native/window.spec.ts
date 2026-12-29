import { readFile } from 'node:fs/promises';
import { join } from 'node:path';
import { expect, test } from './app';

test('the real window connects to the engine, and quits without losing text', async ({ data }) => {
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
  expect(report.webMenu).toBe('blocked');
  expect(report.menu.map(({ title }) => title)).toEqual([
    'apivo',
    'File',
    'Edit',
    'Request',
    'View',
    'Window',
    'Help',
  ]);
  expect(report.menu[0]?.items).toContain('Quit apivo');
  expect(report.menu[1]?.items).toContain('New request');

  const bridge = await data.openBridge();
  await bridge.call('workspace.open', { path: data.shop.path });
  const drafts = await bridge.call('draft.list', {}, data.shop.id);
  expect(JSON.stringify(drafts)).toContain('https://a.test/just-typed');
  await bridge.stop();
});

test('reloading the window keeps typed text, and the log knows the app quit properly', async ({
  data,
}) => {
  test.setTimeout(120_000);
  const { steps } = await data.run('reload.js');
  expect(steps).toEqual(['the text is still there after reloading']);
  const log = await readFile(join(data.folder, 'data/logs/s1post.log'), 'utf8');
  expect(log.trimEnd().split('\n').at(-1)).toMatch(/ {2}app closed$/);
});

test('with a hung page pressing close still closes the window', async ({ data }) => {
  test.setTimeout(120_000);
  await data.run('stuck.js');
  const log = await readFile(join(data.folder, 'data/logs/s1post.log'), 'utf8');
  expect(log).toContain('window main did not close on its own and was closed by force');
});

test('one window per workspace; links and folders reach the right one', async ({ data }) => {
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

test('opened with a folder it goes straight to that workspace', async ({ data }) => {
  test.setTimeout(120_000);
  const report = await data.run('launch.js', {}, { args: ['kho hàng'] });
  expect(report.titles).toBe('[Kho hàng]');
});

test('macOS can hand folders and links to the app', async ({ data }) => {
  test.skip(process.platform !== 'darwin');
  test.setTimeout(120_000);
  const folder = await data.run('launch.js', {}, { opened: [data.depot.path] });
  expect(folder.titles).toBe('[Kho hàng]');

  const link = new URLSearchParams({ workspace: data.depot.id, item: data.receipts });
  const linked = await data.run('launch.js', {}, { opened: [`s1post://open?${link}`] });
  expect(linked.titles).toBe('[Kho hàng]');
  expect(linked.tab).toBe('Phiếu nhập');
});
