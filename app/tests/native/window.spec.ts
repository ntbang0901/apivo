import { spawn } from 'node:child_process';
import { mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { expect, test } from '@playwright/test';
import { type Bridge, startBridge } from '../e2e/bridge';
import { fillSample } from '../e2e/sample';
import { startServer } from '../e2e/server';

const program =
  process.env.S1POST_APP_BIN ?? join(import.meta.dirname, '../../../target/debug/s1post-app');

interface Report {
  steps: string[];
  problems: string[];
  failure: string | null;
  page?: string;
  editorDisplay: string;
  hacked: boolean;
  forbidden: string[];
  typed: string;
  menu: { title: string; items: string[] }[];
}

/** Chạy cửa sổ thật mà không hiện nó ra, trên thư mục dữ liệu cho sẵn. */
async function runWindow(folder: string, server: string): Promise<Report> {
  const probe = join(folder, 'probe.js');
  const report = join(folder, 'report.json');
  const script = await readFile(join(import.meta.dirname, 'probe.js'), 'utf8');
  await writeFile(probe, `window.testServer = ${JSON.stringify(server)};\n${script}`);
  const child = spawn(program, {
    env: {
      ...process.env,
      S1POST_DATA: join(folder, 'data'),
      S1POST_TRASH: join(folder, 'thung-rac'),
      S1POST_SELFTEST: probe,
      S1POST_SELFTEST_REPORT: report,
    },
    stdio: 'inherit',
  });
  const giveUp = setTimeout(() => child.kill(), 60_000);
  const code = await new Promise((done) => child.once('exit', done));
  clearTimeout(giveUp);
  const found = JSON.parse(await readFile(report, 'utf8')) as Report;
  const { failure, problems, page } = found;
  expect({ failure, problems, page, code }).toEqual({
    failure: null,
    problems: [],
    page: undefined,
    code: 0,
  });
  return found;
}

test('cửa sổ thật nối được với phần ruột, và tắt mà không mất chữ', async () => {
  test.setTimeout(120_000);
  const folder = await mkdtemp(join(tmpdir(), 's1post-native-'));
  const server = await startServer();
  let bridge: Bridge = await startBridge(folder);
  const path = join(folder, 'cua-hang-sach');
  const { id } = await bridge.call('workspace.create', { path, name: 'Cửa hàng sách' });
  await bridge.call('state.set', { key: 'lastWorkspace', value: path, app: true });
  // Kịch bản trong trang tìm theo chữ, mà app mặc định nói tiếng của máy đang chạy test.
  const settings = await bridge.call('settings.get');
  await bridge.call('settings.set', { settings: { ...settings, language: 'vi' } });
  await fillSample(
    {
      id,
      path,
      add: async (doc, place = {}) => (await bridge.call('item.create', { doc, place }, id)).id,
      call: (method, params) => bridge.call(method, params, id),
    },
    server.url,
  );
  await bridge.stop();

  const report = await runWindow(folder, server.url);
  expect(report.forbidden).toEqual([]);
  expect(report.hacked).toBe(false);
  expect(report.editorDisplay).toBe('flex');
  expect(report.menu.map(({ title }) => title)).toEqual([
    's1post',
    'Tệp',
    'Sửa',
    'Request',
    'Xem',
    'Cửa sổ',
    'Trợ giúp',
  ]);
  expect(report.menu[1]?.items).toContain('Request mới');

  bridge = await startBridge(folder);
  await bridge.call('workspace.open', { path });
  const drafts = await bridge.call('draft.list', {}, id);
  expect(JSON.stringify(drafts)).toContain('https://a.test/vua-go-xong');
  await bridge.stop();
  await server.stop();
  await rm(folder, { recursive: true, force: true });
});
