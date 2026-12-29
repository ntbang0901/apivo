import { create } from 'zustand';
import { openTab } from './tabs';

/** The item to search for when the vault page was just opened from elsewhere. */
export const useVaultSearch = create<{ query: string }>(() => ({ query: '' }));

export function openVault(name?: string): void {
  if (name !== undefined) useVaultSearch.setState({ query: name });
  openTab({ type: 'vault', id: 'vault' });
}
