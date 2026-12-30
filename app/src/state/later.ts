interface Kind {
  /** A send reads what is written, so it may not leave while this is not stored. */
  isSent?: boolean;
}

/** One gathered write, so fast typing does not become dozens of writes. */
interface Write extends Kind {
  timer: ReturnType<typeof setTimeout>;
  run: () => Promise<unknown>;
}

interface Attempt extends Kind {
  run: Write['run'];
  /** Done even on failure. */
  work: Promise<void>;
  failed: boolean;
}

const waiting = new Map<string, Write>();
/** Writing, or failed with one retry left for when leaving. */
const started = new Map<string, Attempt>();

function begin(key: string, { run, isSent }: Omit<Write, 'timer'>): void {
  // The later waits for the earlier, so a slow old version does not overwrite the new.
  const before = started.get(key);
  const attempt: Attempt = { run, isSent: isSent ?? false, work: Promise.resolve(), failed: false };
  attempt.work = (before && !before.failed ? before.work.then(run) : run()).then(
    () => {
      if (started.get(key) === attempt) started.delete(key);
    },
    // The caller reports the error itself if it is worth reporting.
    () => {
      attempt.failed = true;
    },
  );
  started.set(key, attempt);
}

/** Starts writing now if still waiting. */
export function writeSoon(key: string): void {
  const write = waiting.get(key);
  if (!write) return;
  waiting.delete(key);
  clearTimeout(write.timer);
  begin(key, write);
}

/**
 * Waits `delay` milliseconds then writes. Calling again with the same `key` before then replaces the work.
 */
export function writeLater(
  key: string,
  delay: number,
  run: () => Promise<unknown>,
  { isSent = false }: Kind = {},
): void {
  clearTimeout(waiting.get(key)?.timer);
  waiting.set(key, { run, isSent, timer: setTimeout(() => writeSoon(key), delay) });
}

/** Waiting, not yet writing. */
export const isWaiting = (key: string): boolean => waiting.has(key);

/** Writes everything waiting now, retries failures, and waits. */
async function writeAll(): Promise<void> {
  for (const [key, attempt] of [...started]) {
    if (attempt.failed && !waiting.has(key)) begin(key, attempt);
  }
  for (;;) {
    for (const key of [...waiting.keys()]) writeSoon(key);
    const busy = [...started.values()].filter(({ failed }) => !failed);
    if (!busy.length) break;
    await Promise.all(busy.map(({ work }) => work));
  }
}

/**
 * Before a send: `false` when something it reads could not be stored, so it would leave with the value
 * before. That write stays and is tried again next time.
 */
export async function writeBeforeSending(): Promise<boolean> {
  await writeAll();
  return ![...started.values()].some(({ failed, isSent }) => failed && isSent);
}

/** Must be called before switching workspaces and before quitting. */
export async function writeNow(): Promise<void> {
  await writeAll();
  // Keeping it, the next attempt could write into another workspace.
  for (const [key, { failed }] of [...started]) if (failed) started.delete(key);
}

/**
 * The page is going and nobody can be awaited. The browser cancelled pending calls and refuses new ones from
 * when it started leaving, so anything not certainly written has to be sent again.
 */
export function writeAgain(): void {
  const newest = new Map([...started, ...waiting].map(([key, { run }]) => [key, run]));
  for (const { timer } of waiting.values()) clearTimeout(timer);
  waiting.clear();
  for (const run of newest.values()) run().catch(() => {});
}
