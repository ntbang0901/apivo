import { create } from 'zustand';
import type { LinkState } from '@/engine/api';
import { call, errorMessage, whileHere } from '@/engine/client';
import { onEngine } from '@/state/events';
import { useSession } from '@/state/session';

/** `null` until the first read finishes. */
export const useSync = create<{ state: LinkState | null; problem: string | null }>(() => ({
  state: null,
  problem: null,
}));

export async function refresh(): Promise<void> {
  if (useSession.getState().phase !== 'open') return;
  const here = whileHere();
  try {
    const state = await call('sync.state');
    if (here()) useSync.setState({ state, problem: null });
  } catch (error) {
    // If it cannot be read the status bar stays empty, and the Sync section has a retry button.
    if (here()) useSync.setState({ state: null, problem: errorMessage(error) });
  }
}

export const isLinked = (state: LinkState | null): state is LinkState =>
  state !== null && state.phase !== 'off';

let started = false;

export function watchSync(): void {
  if (started) return;
  started = true;
  onEngine('syncChanged', ({ state }) => useSync.setState({ state }));
  onEngine('resync', () => void refresh());
  onEngine('remotesChanged', () => void refresh());
  useSession.subscribe(({ workspace, phase }, before) => {
    const switched = workspace?.id !== before.workspace?.id;
    if (switched) useSync.setState({ state: null, problem: null });
    if (phase === 'open' && (before.phase !== 'open' || switched)) void refresh();
  });
  void refresh();
}
