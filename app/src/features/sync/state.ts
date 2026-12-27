import { create } from 'zustand';
import type { SyncState } from '@/engine/api';
import { call, whileHere } from '@/engine/client';
import { onEngine } from '@/state/events';
import { useSession } from '@/state/session';

/** `null` khi chưa đọc xong lần đầu. */
export const useSync = create<{ state: SyncState | null }>(() => ({ state: null }));

export async function refresh(): Promise<void> {
  if (useSession.getState().phase !== 'open') return;
  const here = whileHere();
  // Đọc không được thì thanh trạng thái để trống, mục Đồng bộ có nút thử lại.
  const state = await call('sync.state').catch(() => null);
  if (here()) useSync.setState({ state });
}

export const isLinked = (state: SyncState | null): state is SyncState =>
  state !== null && state.phase !== 'off';

let started = false;
let later: ReturnType<typeof setTimeout> | undefined;

/** Lượt đồng bộ xong ngay thì thanh dưới không chớp chữ "đang đồng bộ". */
function receive(state: SyncState): void {
  clearTimeout(later);
  if (state.phase === 'working') later = setTimeout(() => useSync.setState({ state }), 200);
  else useSync.setState({ state });
}

export function watchSync(): void {
  if (started) return;
  started = true;
  onEngine('syncChanged', ({ state }) => receive(state));
  onEngine('resync', () => void refresh());
  onEngine('remotesChanged', () => void refresh());
  useSession.subscribe(({ workspace, phase }, before) => {
    const switched = workspace?.id !== before.workspace?.id;
    if (switched) {
      clearTimeout(later);
      useSync.setState({ state: null });
    }
    if (phase === 'open' && (before.phase !== 'open' || switched)) void refresh();
  });
  void refresh();
}
