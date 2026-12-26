import { create } from 'zustand';
import type { ConsoleEntry } from '@/engine/api';
import { call, whileHere } from '@/engine/client';
import { onEngine } from '@/state/events';
import { useSession } from '@/state/session';

/** Nhiều hơn thế thì không ai đọc hết, mà bộ nhớ thì cứ phình ra. */
const MOST = 5000;

/** Script in cả nghìn dòng thì vẽ lại theo từng đợt, mỗi đợt cách nhau chừng này mili giây. */
const GATHER = 40;
let arrived: ConsoleEntry[] = [];

export const useConsole = create<{ entries: ConsoleEntry[] }>(() => ({ entries: [] }));

async function load(): Promise<void> {
  const isHere = whileHere();
  const entries = await call('console.list').catch(() => []);
  if (isHere()) useConsole.setState({ entries });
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
    return { entries: [...known, ...added].slice(-MOST) };
  });
}

onEngine('resync', () => void load());
useSession.subscribe(({ workspace }, before) => {
  if (workspace?.id === before.workspace?.id) return;
  arrived = [];
  useConsole.setState({ entries: [] });
  if (workspace) void load();
});
