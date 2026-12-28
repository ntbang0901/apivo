import { create } from 'zustand';
import type { ConsoleEntry } from '@/engine/api';
import { call, whileHere } from '@/engine/client';
import { onEngine } from '@/state/events';
import { useSession } from '@/state/session';

/** Nhiều hơn thế thì không ai đọc hết, mà bộ nhớ thì cứ phình ra. */
const MOST = 5000;
/** Số ký tự của mọi dòng cộng lại. Một dòng mang phần đầu của body nên có khi nặng cả trăm KB. */
const MOST_LENGTH = 16 * 1024 * 1024;

/** Script in cả nghìn dòng thì vẽ lại theo từng đợt, mỗi đợt cách nhau chừng này mili giây. */
const GATHER = 40;
let arrived: ConsoleEntry[] = [];

export const useConsole = create<{ entries: ConsoleEntry[] }>(() => ({ entries: [] }));

async function load(): Promise<void> {
  const isHere = whileHere();
  const entries = await call('console.list').catch(() => []);
  if (isHere()) useConsole.setState({ entries: newest(entries) });
}

export async function clearConsole(): Promise<void> {
  const isHere = whileHere();
  await call('console.clear');
  if (!isHere()) return;
  arrived = [];
  useConsole.setState({ entries: [] });
}

onEngine('console', ({ entries }) => {
  if (!arrived.length) setTimeout(show, GATHER);
  arrived.push(...entries);
});

function show(): void {
  const fresh = arrived;
  arrived = [];
  useConsole.setState(({ entries }) => {
    // Dòng đã có mà tới lần nữa là vì app vừa biết thêm bí mật và che lại dòng đó.
    const latest = new Map(fresh.map((entry) => [entry.id, entry]));
    const last = entries.at(-1)?.id ?? -1;
    const known = entries.map((entry) => latest.get(entry.id) ?? entry);
    const added = [...latest.values()].filter(({ id }) => id > last);
    return { entries: newest([...known, ...added]) };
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

/** Những dòng cuối vừa với giới hạn. Dòng mới nhất luôn còn, dù một mình nó đã vượt mức. */
function newest(entries: ConsoleEntry[]): ConsoleEntry[] {
  let from = entries.length;
  for (let length = 0; from > 0 && entries.length - from < MOST; from--) {
    const entry = entries[from - 1] as ConsoleEntry;
    length += weigh(entry);
    if (length > MOST_LENGTH && from < entries.length) break;
  }
  return entries.slice(from);
}

onEngine('resync', () => void load());
useSession.subscribe(({ workspace }, before) => {
  if (workspace?.id === before.workspace?.id) return;
  arrived = [];
  useConsole.setState({ entries: [] });
  if (workspace) void load();
});
