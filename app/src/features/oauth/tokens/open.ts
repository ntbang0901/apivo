import { create } from 'zustand';
import { openTab } from '@/state/tabs';

/** Token đang xem. `null` là token đầu danh sách. */
export const useChosenToken = create<{ id: string | null }>(() => ({ id: null }));

export function openTokens(id?: string): void {
  if (id) useChosenToken.setState({ id });
  openTab({ type: 'tokens', id: 'all' });
}
