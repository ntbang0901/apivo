import { execFile, spawn } from 'node:child_process';
import { constants } from 'node:fs';
import { copyFile, mkdir, mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { promisify } from 'node:util';
import { test as base, expect } from '@playwright/test';
import { blankCollection } from '../../src/state/blank';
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
  titles?: string;
  /** The tab open at the end. */
  tab?: string;
  menu: { title: string; items: string[] }[];
}

interface Place {
  id: string;
  path: string;
}

export interface Data {
  /** The folder holding everything of this test. */
  folder: string;
  /** The workspace opened last time. */
  shop: Place;
  depot: Place;
  /** ID of collection "Phiếu nhập" in `depot`. */
  receipts: string;
  /** IDs by name of the items in `shop`. */
  items: Record<string, string>;
  server: string;
  openBridge(): Promise<Bridge>;
  /** Runs the real window without showing it, with this probe. */
  run<Found>(script: string, given?: object, launch?: Launch): Promise<Report & Found>;
}

interface Launch {
  args?: string[];
  /** Asks macOS to open the app with these, as when clicking a link or dropping a folder on the app icon. */
  opened?: string[];
}

const read = (name: string) => readFile(join(import.meta.dirname, name), 'utf8');
const run = promisify(execFile);
const LAUNCH_SERVICES =
  '/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister';

/** A background app: no Dock icon and no fighting the user's windows. */
async function makeBundle(folder: string): Promise<string> {
  const bundle = join(folder, 's1post thử.app');
  // Overwriting a file that just ran, macOS remembers the old signature and sometimes refuses to open it.
  await rm(bundle, { recursive: true, force: true });
  const info = join(bundle, 'Contents/Info.plist');
  await mkdir(join(bundle, 'Contents/MacOS'), { recursive: true });
  const inside = join(bundle, 'Contents/MacOS/s1post-app');
  await copyFile(program, inside, constants.COPYFILE_FICLONE);
  await copyFile(join(import.meta.dirname, '../../src-tauri/Info.plist'), info);
  const facts = {
    CFBundleExecutable: 'string s1post-app',
    CFBundleIdentifier: 'string dev.s1post.selftest',
    CFBundlePackageType: 'string APPL',
    LSBackgroundOnly: 'bool true',
  };
  for (const [name, value] of Object.entries(facts)) {
    await run('/usr/libexec/PlistBuddy', ['-c', `Add :${name} ${value}`, info]);
  }
  return bundle;
}

/**
 * Opens through macOS then waits for the app to quit. Then macOS must forget the app, or it keeps the links.
 */
async function openWith(bundle: string, things: string[], env: Record<string, string>) {
  const values = Object.entries(env).flatMap(([name, value]) => ['--env', `${name}=${value}`]);
  try {
    await run('open', ['-W', '-n', '-g', '-j', ...values, '-a', bundle, ...things], {
      timeout: 60_000,
    });
  } finally {
    await run(LAUNCH_SERVICES, ['-u', bundle]);
  }
}

export const test = base.extend<{ data: Data }>({
  // biome-ignore lint/correctness/noEmptyPattern: Playwright requires this form
  data: async ({}, use) => {
    const folder = await mkdtemp(join(tmpdir(), 's1post-native-'));
    const server = await startServer();
    const bridge = await startBridge(folder);
    const create = async (name: string, at: string): Promise<Place> => {
      const path = join(folder, at);
      const { id } = await bridge.call('workspace.create', { path, name });
      return { id, path };
    };
    const shop = await create('Cửa hàng sách', 'cua-hang-sach');
    const depot = await create('Kho hàng', 'kho hàng');
    const doc = { kind: 'collection' as const, ...blankCollection('Phiếu nhập') };
    const receipts = await bridge.call('item.create', { doc, place: {} }, depot.id);
    await bridge.call('state.set', { key: 'lastWorkspace', value: shop.path, app: true });
    // The probe finds by text, while the app speaks the language of the machine running the test.
    const settings = await bridge.call('settings.get');
    await bridge.call('settings.set', { settings: { ...settings, language: 'vi' } });
    await fillSample(
      {
        ...shop,
        add: async (doc, place = {}) =>
          (await bridge.call('item.create', { doc, place }, shop.id)).id,
        call: (method, params) => bridge.call(method, params, shop.id),
      },
      server.url,
    );
    const { nodes } = await bridge.call('workspace.tree', {}, shop.id);
    const items = Object.fromEntries(Object.values(nodes).map(({ id, name }) => [name, id]));
    await bridge.stop();

    const runWindow: Data['run'] = async (script, given = {}, { args = [], opened } = {}) => {
      const probe = join(folder, 'probe.js');
      const report = join(folder, 'report.json');
      const values = JSON.stringify({ server: server.url, shop, depot, ...given });
      const parts = [await read('common.js'), `window.given = ${values};`, await read(script)];
      await writeFile(probe, parts.join('\n'));
      const env = {
        S1POST_DATA: join(folder, 'data'),
        S1POST_TRASH: join(folder, 'thung-rac'),
        S1POST_SELFTEST: probe,
        S1POST_SELFTEST_REPORT: report,
      };
      let code = 0;
      if (opened) await openWith(await makeBundle(folder), opened, env);
      else {
        const options = { cwd: folder, env: { ...process.env, ...env }, stdio: 'inherit' } as const;
        const child = spawn(program, args, options);
        const giveUp = setTimeout(() => child.kill(), 60_000);
        code = await new Promise((done) => child.once('exit', done));
        clearTimeout(giveUp);
      }
      const found = JSON.parse(await readFile(report, 'utf8'));
      await rm(report);
      const { failure, problems, page } = found;
      expect({ failure, problems, page, titles: failure && found.titles, code }).toEqual({
        failure: null,
        problems: [],
        page: undefined,
        titles: null,
        code: 0,
      });
      return found;
    };
    await use({
      folder,
      shop,
      depot,
      receipts: receipts.id,
      items,
      server: server.url,
      openBridge: () => startBridge(folder),
      run: runWindow,
    });
    await server.stop();
    await rm(folder, { recursive: true, force: true });
  },
});

export { expect };
