import { create } from 'zustand';
import type { ConsoleEntry } from '@/engine/api';
import { call, whileHere } from '@/engine/client';
import { onEngine } from '@/state/events';
import { useSession } from '@/state/session';

/** More than this nobody reads, while memory keeps growing. */
const MOST = 5000;
/** Characters of all lines together. A line carries the start of a body, so it can weigh hundreds of KB. */
const MOST_LENGTH = 16 * 1024 * 1024;

/** When a script prints thousands of lines, redraw in batches this many milliseconds apart. */
const GATHER = 40;
let arrived: ConsoleEntry[] = [];

interface Shown {
  entries: ConsoleEntry[];
  /** Old lines have been dropped to make room. */
  isCut: boolean;
}

const EMPTY: Shown = { entries: [], isCut: false };
export const useConsole = create<Shown>(() => EMPTY);

async function load(): Promise<void> {
  const isHere = whileHere();
  const entries = await call('console.list').catch(() => []);
  if (!isHere()) return;
  const kept = newest(entries);
  // The engine keeps no more than this many lines either, so reaching the count means lines were dropped.
  useConsole.setState({ entries: kept, isCut: entries.length === MOST || kept !== entries });
}

export async function clearConsole(): Promise<void> {
  const isHere = whileHere();
  await call('console.clear');
  if (!isHere()) return;
  arrived = [];
  useConsole.setState(EMPTY);
}

onEngine('console', ({ entries }) => {
  if (!arrived.length) setTimeout(show, GATHER);
  arrived.push(...entries);
});

function show(): void {
  const fresh = arrived;
  arrived = [];
  useConsole.setState(({ entries, isCut }) => {
    // A known line arriving again means the app just learned more secrets and masked it again.
    const latest = new Map(fresh.map((entry) => [entry.id, entry]));
    const last = entries.at(-1)?.id ?? -1;
    const known = entries.map((entry) => latest.get(entry.id) ?? entry);
    const added = [...latest.values()].filter(({ id }) => id > last);
    const all = [...known, ...added];
    const kept = newest(all);
    return { entries: kept, isCut: isCut || kept !== all };
  });
}

const weights = new WeakMap<ConsoleEntry, number>();

function weigh(entry: ConsoleEntry): number {
  let weight = weights.get(entry);
  if (weight === undefined) {
    weight = JSON.stringify(entry.body).length;
    weights.set(entry, weight);
  }
  return weight;
}

/** The last lines that fit the limit. The newest one always stays, even when it alone is over it. */
function newest(entries: ConsoleEntry[]): ConsoleEntry[] {
  let from = entries.length;
  for (let length = 0; from > 0 && entries.length - from < MOST; from--) {
    const entry = entries[from - 1] as ConsoleEntry;
    length += weigh(entry);
    if (length > MOST_LENGTH && from < entries.length) break;
  }
  return from ? entries.slice(from) : entries;
}

onEngine('resync', () => void load());
useSession.subscribe(({ workspace }, before) => {
  if (workspace?.id === before.workspace?.id) return;
  arrived = [];
  useConsole.setState(EMPTY);
  if (workspace) void load();
});
