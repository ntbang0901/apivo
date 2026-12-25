import { create } from 'zustand';
import type { ConsoleEntry } from '@/engine/api';
import { call } from '@/engine/client';
import { onEngine } from '@/state/events';
import { useSession } from '@/state/session';

/** Nhiều hơn thế thì không ai đọc hết, mà bộ nhớ thì cứ phình ra. */
const MOST = 5000;

export const useConsole = create<{ entries: ConsoleEntry[] }>(() => ({ entries: [] }));

async function load(): Promise<void> {
  const entries = await call('console.list').catch(() => []);
  useConsole.setState({ entries });
}

export async function clearConsole(): Promise<void> {
  await call('console.clear');
  useConsole.setState({ entries: [] });
}

onEngine('console', ({ entries: fresh }) => {
  useConsole.setState(({ entries }) => {
    // Danh sách vừa tải có thể đã gồm vài dòng của tin này.
    const last = entries.at(-1)?.id ?? -1;
    return { entries: [...entries, ...fresh.filter(({ id }) => id > last)].slice(-MOST) };
  });
});
onEngine('resync', () => void load());
useSession.subscribe(({ workspace }, before) => {
  if (workspace?.id === before.workspace?.id) return;
  useConsole.setState({ entries: [] });
  if (workspace) void load();
});
