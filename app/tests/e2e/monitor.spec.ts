import { type ChildProcess, execFile } from 'node:child_process';
import { readFile } from 'node:fs/promises';
import { createServer } from 'node:http';
import type { AddressInfo } from 'node:net';
import { join } from 'node:path';
import { expect, test } from '@playwright/test';
import type { Api } from '../../src/engine/api';
import { type Bridge, commandLine, startBridge } from './bridge';

const SLOW = 1500;
const MINUTE = 60_000;

/** A server whose status code can be changed, answering slowly at `/cham`. */
async function monitored() {
  const state = { status: 200, received: [] as string[] };
  const server = createServer((request, response) => {
    state.received.push(request.url ?? '');
    const reply = () => response.writeHead(state.status).end('ok');
    if (request.url?.startsWith('/cham')) setTimeout(reply, SLOW);
    else reply();
  });
  await new Promise<void>((done) => server.listen(0, '127.0.0.1', done));
  return {
    state,
    url: `http://127.0.0.1:${(server.address() as AddressInfo).port}`,
    stop: () =>
      new Promise<void>((done) => {
        server.close(() => done());
        server.closeAllConnections();
      }),
  };
}

interface Ran {
  code: number;
  out: string;
  err: string;
}

/** The built command line, sharing the data folder with the open app. */
function s1post({ folder }: Bridge, args: string[]) {
  const env = {
    ...process.env,
    HOME: join(folder, 'nha'),
    S1POST_DATA: join(folder, 'data'),
    S1POST_TRASH: join(folder, 'thung-rac'),
    S1POST_BACKGROUND: join(folder, 'nen'),
  };
  let child: ChildProcess | undefined;
  // The fake server runs in the test process, so the command line must not be awaited blocking.
  const done = new Promise<Ran>((finish) => {
    child = execFile(commandLine, ['monitor', ...args], { env }, (error, out, err) =>
      finish({ code: error ? Number(error.code ?? -1) : 0, out, err }),
    );
  });
  return Object.assign(done, { child: child as ChildProcess });
}

async function shop(bridge: Bridge, url: string, slow = false) {
  const path = join(bridge.folder, 'cua-hang');
  const { id } = await bridge.call('workspace.create', { path, name: 'Cửa hàng' });
  const add = async (name: string, kind: 'collection' | 'request', more = {}, parent?: string) => {
    const doc = { kind, name, ...more } as Api['item.create']['params']['doc'];
    const place = parent ? { parent } : {};
    return (await bridge.call('item.create', { doc, place }, id)).id;
  };
  const collection = await add('Orders', 'collection');
  const request = {
    method: 'GET',
    url: `${url}/${slow ? 'cham' : 'don'}`,
    scripts: { afterResponse: "pm.test('còn sống', () => pm.response.to.have.status(200));" },
  };
  await add('Danh sách đơn', 'request', request, collection);
  const monitor = async (cron: string) => {
    const doc = {
      name: 'Còn sống',
      targets: [collection],
      schedule: { cron, timezone: 'UTC' },
    } as Api['monitor.save']['params']['doc'];
    return (await bridge.call('monitor.save', { doc }, id)).id;
  };
  return { id, path, collection, add, monitor };
}

/** The next minute mark, one second past. */
const nextMinute = (more = 0) =>
  String((Math.floor(Date.now() / MINUTE) + 1 + more) * MINUTE + 1000);

test('create, run, review, pause, delete, restore and turn on background runs from the command line', async () => {
  const bridge = await startBridge();
  const server = await monitored();
  try {
    const { id, path } = await shop(bridge, server.url);
    const at = ['--workspace', path];
    const created = await s1post(bridge, ['create', '--collection', 'Orders', ...at]);
    expect(created.code, created.err).toBe(0);
    expect(created.out).toContain('Result: passed. 1 request');
    const listed = await s1post(bridge, ['list', ...at]);
    expect(listed.out).toContain('Orders');
    // The open app sees the monitor just created from the command line, and its round.
    const seen = async () => {
      const all = await bridge.call('monitor.list', undefined, id);
      return all.map((one) => [one.name, one.health]);
    };
    await expect.poll(seen).toEqual([['Orders', 'healthy']]);
    expect(await bridge.call('run.list', undefined, id)).toEqual([]);

    server.state.status = 500;
    const failed = await s1post(bridge, ['run', 'Orders', ...at]);
    expect(failed.code, failed.out).toBe(1);
    expect(failed.out).toContain('Danh sách đơn');
    const runs = await s1post(bridge, ['runs', 'Orders', ...at]);
    expect(runs.out).toContain('tests failed');
    const metrics = await s1post(bridge, ['metrics', 'Orders', '--json', ...at]);
    expect(JSON.parse(metrics.out).total).toMatchObject({ runs: 2, failed: 1 });

    for (const args of [['pause'], ['delete', '--yes'], ['restore']]) {
      const [command, ...flags] = args as [string, ...string[]];
      const ran = await s1post(bridge, [command, 'Orders', ...flags, ...at]);
      expect(ran.code, ran.err).toBe(0);
    }
    const back = await s1post(bridge, ['runs', 'Orders', '--json', ...at]);
    expect(JSON.parse(back.out)).toHaveLength(2);

    const on = await s1post(bridge, ['background', 'on', '--json']);
    // No operating system calls back, so the command says truthfully that nothing ran.
    expect(on.code, on.err).toBe(1);
    const status = JSON.parse(on.out);
    expect(status).toMatchObject({ supported: true, on: true, running: false });
    if (process.platform === 'darwin') {
      const lint = await new Promise<number>((done) => {
        execFile('plutil', ['-lint', status.file], (error) => done(error ? 1 : 0));
      });
      expect(lint).toBe(0);
      const agent = await readFile(status.file, 'utf8');
      expect(agent).toContain('<string>tick</string>');
      expect(agent).toContain(join(bridge.folder, 'data'));
    }
    expect((await s1post(bridge, ['background', 'off'])).code).toBe(0);
  } finally {
    await server.stop();
    await bridge.stop();
  }
});

test("a background round does not disturb the app's running run, and the app learns at once", async () => {
  const bridge = await startBridge(undefined, { flags: ['--no-clock'] });
  const server = await monitored();
  const closed = new AbortController();
  try {
    const { id, add, monitor } = await shop(bridge, server.url);
    await monitor('* * * * *');
    const slow = await add('Chậm', 'collection');
    for (const name of ['Một', 'Hai', 'Ba']) {
      await add(name, 'request', { method: 'GET', url: `${server.url}/cham` }, slow);
    }
    const { origin, hash } = new URL(bridge.url);
    const token = new URLSearchParams(hash.slice(1)).get('token');
    const stream = await fetch(`${origin}/events?token=${token}`, { signal: closed.signal });
    let heard = '';
    const reader = (stream.body as ReadableStream<Uint8Array>).getReader();
    void (async () => {
      for (;;) {
        const { value, done } = await reader.read();
        if (done) return;
        heard += new TextDecoder().decode(value);
      }
    })().catch(() => {});

    const params = { targets: [slow], config: {} } as Api['run.start']['params'];
    const running = await bridge.call('run.start', params, id);
    await new Promise((done) => setTimeout(done, 300));
    heard = '';
    const ticked = await s1post(bridge, ['tick', '--at', nextMinute()]);
    expect(ticked.code, ticked.err).toBe(0);
    await expect.poll(() => /monitorsChanged|monitorRan/.test(heard), { timeout: 3000 }).toBe(true);
    const state = async () => (await bridge.call('run.open', { run: running.id }, id)).entry.state;
    await expect.poll(state, { timeout: 15_000 }).toBe('completed');
    const [summary] = await bridge.call('monitor.list', undefined, id);
    expect(summary?.last?.outcome).toBe('passed');
  } finally {
    closed.abort();
    await server.stop();
    await bridge.stop();
  }
});

test('while the app holds the schedule the background process runs nothing', async () => {
  const bridge = await startBridge();
  const server = await monitored();
  try {
    const { monitor, path } = await shop(bridge, server.url);
    await monitor('0 0 1 1 *');
    const newYear = String(Date.UTC(new Date().getUTCFullYear() + 1, 0, 1) + 1000);
    const ticked = await s1post(bridge, ['tick', '--at', newYear]);
    expect(ticked.code, ticked.err).toBe(0);
    const runs = await s1post(bridge, ['runs', 'Còn sống', '--json', '--workspace', path]);
    expect(JSON.parse(runs.out)).toEqual([]);
    expect(server.state.received).toEqual([]);
  } finally {
    await server.stop();
    await bridge.stop();
  }
});

test('a background process killed midway still lets the next call run', async () => {
  const bridge = await startBridge(undefined, { flags: ['--no-clock'] });
  const server = await monitored();
  try {
    const { monitor, path } = await shop(bridge, server.url, true);
    await monitor('* * * * *');
    const first = s1post(bridge, ['tick', '--at', nextMinute()]);
    await expect.poll(() => server.state.received.length, { timeout: 10_000 }).toBe(1);
    first.child.kill('SIGKILL');
    await first;
    const again = await s1post(bridge, ['tick', '--at', nextMinute(1)]);
    expect(again.code, again.err).toBe(0);
    const runs = await s1post(bridge, ['runs', 'Còn sống', '--json', '--workspace', path]);
    const outcomes = (JSON.parse(runs.out) as { outcome: string }[]).map((point) => point.outcome);
    expect(outcomes).toContain('passed');
    expect(outcomes).toContain('stopped');
  } finally {
    await server.stop();
    await bridge.stop();
  }
});
