import { execFile, execFileSync } from 'node:child_process';
import { promisify } from 'node:util';
import type { Page } from '@playwright/test';

/** Số đo bằng MB của một tiến trình vẽ trang, như Activity Monitor tính. */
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

/** Số của mọi tiến trình vẽ trang, lấy trước khi biết tiến trình nào là của `page`. */
async function measureAll(): Promise<Map<number, Footprint>> {
  const found = new Map<number, Footprint>();
  await Promise.all(
    webContents().map(async (pid) => {
      // Tiến trình của người khác có thể tắt giữa chừng.
      const one = await measure(pid).catch(() => null);
      if (one) found.set(pid, one);
    }),
  );
  return found;
}

export interface Gauge {
  /** Số trước khi có ai dọn rác, tức là số người dùng thấy. */
  now(): Promise<number>;
  /** Số sau khi dọn rác, tức là thứ app thật sự đang giữ. */
  kept(): Promise<number>;
  peak(): Promise<number>;
  /** Phần heap không còn tham chiếu nào dẫn tới. Đo xong thì chính việc chụp heap làm tiến trình nặng thêm. */
  stranded(): Promise<number>;
}

/**
 * Những tiến trình phình ra khi `page` giữ tạm một khối lớn. Mỗi lần một cỡ khác, để hai bài đo chạy cùng
 * lúc không nhận nhầm tiến trình của nhau.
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
 * Tìm tiến trình đang vẽ `page`. Trang khác trên máy cũng có thể phình đúng lúc đó, nên phải thử tới khi
 * chỉ còn một. `first` là số của nó trước lần thử đầu, tức là trước khi việc đo làm nó nặng thêm.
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
  if (pid === undefined || grew.length > 1) throw new Error('Không tìm ra tiến trình vẽ trang');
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

/** Một lần dọn chưa trả hết: WebKit trả trang nhớ ở lượt sau, và worker tự dọn chậm hơn. */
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

/** Ảnh chụp heap của WebKit: hai danh sách phẳng, mỗi nút và mỗi cạnh bốn số. */
interface Heap {
  /** Tên, cỡ bằng byte, loại, cờ. */
  nodes: number[];
  /** Nút trỏ đi, nút được trỏ tới, loại, dữ liệu. */
  edges: number[];
}

async function stranded(page: Page): Promise<number> {
  const session = sessionOf(page);
  // Bật lần thứ hai thì bộ gỡ lỗi báo lỗi.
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
  // Nút 0 là gốc.
  const held = new Set([0]);
  for (const node of held) for (const next of leads.get(node) ?? []) held.add(next);
  let bytes = 0;
  for (let at = 0; at < nodes.length; at += 4) {
    if (!held.has(nodes[at] ?? 0)) bytes += nodes[at + 1] ?? 0;
  }
  return bytes / 1048576;
}

/**
 * Playwright bật phần theo dõi mạng của bộ gỡ lỗi, và WebKit khi đó giữ nội dung của mọi lời gọi. App
 * thật không có thứ đó, nên đo mà để nguyên thì thấy rò rỉ không có thật.
 */
const silenceInspector = (page: Page): Promise<unknown> => sessionOf(page).send('Network.disable');
