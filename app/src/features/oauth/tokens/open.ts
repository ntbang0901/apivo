import { create } from 'zustand';
import { openTab } from '@/state/tabs';

/** The token being viewed. `null` is the first in the list. */
export const useChosenToken = create<{ id: string | null }>(() => ({ id: null }));

export function openTokens(id?: string): void {
  if (id) useChosenToken.setState({ id });
  openTab({ type: 'tokens', id: 'all' });
}
