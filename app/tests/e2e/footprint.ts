import { execFile, execFileSync } from 'node:child_process';
import { promisify } from 'node:util';
import type { Page } from '@playwright/test';

/** Size in MB of one process that renders the page, as Activity Monitor counts it. */
export interface Footprint {
  all: number;
  peak: number;
}

const run = promisify(execFile);
const UNITS = { KB: 1 / 1024, MB: 1, GB: 1024 } as const;

function read(out: string, pattern: RegExp): number {
  const found = out.match(pattern);
  return found ? Number(found[1]) * UNITS[found[2] as keyof typeof UNITS] : 0;
}

async function measure(pid: number): Promise<Footprint> {
  const { stdout } = await run('footprint', [String(pid)]);
  return {
    all: read(stdout, /Footprint: ([\d.]+) (KB|MB|GB)/),
    peak: read(stdout, /phys_footprint_peak: ([\d.]+) (KB|MB|GB)/),
  };
}

const webContents = (): number[] =>
  execFileSync('ps', ['-Ao', 'pid=,command='], { encoding: 'utf8', maxBuffer: 1e8 })
    .split('\n')
    .filter((line) => line.includes('WebKit.WebContent'))
    .map((line) => Number.parseInt(line, 10));

/** Sizes of every rendering process, taken before knowing which one belongs to `page`. */
async function measureAll(): Promise<Map<number, Footprint>> {
  const found = new Map<number, Footprint>();
  await Promise.all(
    webContents().map(async (pid) => {
      // Another user's process can exit midway.
      const one = await measure(pid).catch(() => null);
      if (one) found.set(pid, one);
    }),
  );
  return found;
}

export interface Gauge {
  /** The figure before anyone collects garbage, which is what the user sees. */
  now(): Promise<number>;
  /** The figure after garbage collection, which is what the app really holds. */
  kept(): Promise<number>;
  peak(): Promise<number>;
  /**
   * The part of the heap nothing refers to any more. Once measured, taking the heap snapshot itself makes the
   * process heavier.
   */
  stranded(): Promise<number>;
}

/**
 * The processes that grow while `page` holds a large block for a moment. A different size each time, so two
 * measurements running together do not mistake each other's process.
 */
async function swollen(page: Page): Promise<{ grew: number[]; before: Map<number, Footprint> }> {
  const balloon = 200 + Math.random() * 300;
  const before = await measureAll();
  await page.evaluate((size) => {
    const block = new Uint8Array(size * 1048576);
    for (let at = 0; at < block.length; at += 4096) block[at] = 1;
    Object.assign(window, { balloon_: block });
  }, balloon);
  const after = await measureAll();
  await page.evaluate(() => Object.assign(window, { balloon_: null }));
  await collect(page);
  const grew = [...after]
    .filter(([pid, { all }]) => {
      const more = all - (before.get(pid)?.all ?? all);
      return more > balloon * 0.9 && more < balloon * 1.2;
    })
    .map(([pid]) => pid);
  return { grew, before };
}

/**
 * Finds the process rendering `page`. Another page on the machine can grow at that very moment, so it retries
 * until only one is left. `first` is its figure before the first try, before measuring made it heavier.
 */
export async function gaugeOf(page: Page): Promise<Gauge & { first: number }> {
  await silenceInspector(page);
  let { grew, before } = await swollen(page);
  const first = before;
  for (let tries = 0; grew.length !== 1 && tries < 6; tries++) {
    const again = (await swollen(page)).grew;
    grew = grew.length ? grew.filter((pid) => again.includes(pid)) : again;
  }
  const [pid] = grew;
  if (pid === undefined || grew.length > 1)
    throw new Error('could not find the process rendering the page');
  return {
    first: first.get(pid)?.all ?? 0,
    now: async () => (await measure(pid)).all,
    kept: async () => {
      await collect(page);
      return (await measure(pid)).all;
    },
    peak: async () => (await measure(pid)).peak,
    stranded: () => stranded(page),
  };
}

/**
 * One collection does not return everything: WebKit gives pages back on the next round, and workers collect
 * more slowly.
 */
async function collect(page: Page): Promise<void> {
  await page.requestGC();
  await page.waitForTimeout(500);
  await page.requestGC();
  await page.waitForTimeout(1500);
}

type Session = { send(method: string): Promise<unknown> };

const sessionOf = (page: Page): Session => {
  type Inner = { delegate: { _session: Session } };
  const { _connection } = page as unknown as { _connection: { toImpl(page: Page): Inner } };
  return _connection.toImpl(page).delegate._session;
};

/** WebKit's heap snapshot: two flat lists, four numbers per node and per edge. */
interface Heap {
  /** Name, size in bytes, class, flags. */
  nodes: number[];
  /** Source node, target node, type, data. */
  edges: number[];
}

async function stranded(page: Page): Promise<number> {
  const session = sessionOf(page);
  // The debugger reports an error when enabled twice.
  await session.send('Heap.enable').catch(() => {});
  const { snapshotData } = (await session.send('Heap.snapshot')) as { snapshotData: string };
  const { nodes, edges } = JSON.parse(snapshotData) as Heap;
  const leads = new Map<number, number[]>();
  for (let at = 0; at < edges.length; at += 4) {
    const [from = 0, to = 0] = [edges[at], edges[at + 1]];
    const known = leads.get(from);
    if (known) known.push(to);
    else leads.set(from, [to]);
  }
  // Node 0 is the root.
  const held = new Set([0]);
  for (const node of held) for (const next of leads.get(node) ?? []) held.add(next);
  let bytes = 0;
  for (let at = 0; at < nodes.length; at += 4) {
    if (!held.has(nodes[at] ?? 0)) bytes += nodes[at + 1] ?? 0;
  }
  return bytes / 1048576;
}

/**
 * Playwright turns on the debugger's network tracking, and WebKit then keeps the content of every call. The
 * real app has no such thing, so measuring with it on shows a leak that does not exist.
 */
const silenceInspector = (page: Page): Promise<unknown> => sessionOf(page).send('Network.disable');
