import { create } from 'zustand';
import type { LinkState } from '@/engine/api';
import { call, whileHere } from '@/engine/client';
import { onEngine } from '@/state/events';
import { useSession } from '@/state/session';

/** `null` khi chưa đọc xong lần đầu. */
export const useSync = create<{ state: LinkState | null }>(() => ({ state: null }));

export async function refresh(): Promise<void> {
  if (useSession.getState().phase !== 'open') return;
  const here = whileHere();
  // Đọc không được thì thanh trạng thái để trống, mục Đồng bộ có nút thử lại.
  const state = await call('sync.state').catch(() => null);
  if (here()) useSync.setState({ state });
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
    if (switched) useSync.setState({ state: null });
    if (phase === 'open' && (before.phase !== 'open' || switched)) void refresh();
  });
  void refresh();
}
